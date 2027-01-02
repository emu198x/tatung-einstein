//! Intel 8251A Programmable Communication Interface, in its asynchronous mode.
//!
//! Nothing here belongs to the Einstein, so this can become a crate of its own
//! when a second machine needs the chip.
//!
//! Written from Intel's data sheet *8251A Programmable Communication Interface*
//! (Intel Corporation, 1993 printing). The two flag-timing diagrams on its
//! page 23 settle when each status bit moves.
//!
//! # What is left out
//!
//! - **Synchronous mode.** The chip takes a synchronous mode byte and the sync
//!   characters after it, so the data sheet's reset sequence (three zeros, then
//!   `$40`) works. It then sends and receives nothing.
//! - **Delays inside the chip.** A status bit moves on the clock edge that
//!   causes it. The data sheet allows up to 28 clock periods more.

use serde::{Deserialize, Serialize};

const TX_ENABLE: u8 = 0x01;
const RX_ENABLE: u8 = 0x04;
const SEND_BREAK: u8 = 0x08;
const ERROR_RESET: u8 = 0x10;
const REQUEST_TO_SEND: u8 = 0x20;
const INTERNAL_RESET: u8 = 0x40;

const TX_READY: u8 = 0x01;
const RX_READY: u8 = 0x02;
const TX_EMPTY: u8 = 0x04;
const PARITY_ERROR: u8 = 0x08;
const OVERRUN_ERROR: u8 = 0x10;
const FRAMING_ERROR: u8 = 0x20;
const BREAK_DETECT: u8 = 0x40;
const DATA_SET_READY: u8 = 0x80;

/// What the next write to the control address is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Expecting {
    Mode,
    /// That many sync characters, which the mode byte asked for.
    SyncCharacters(u8),
    Command,
}

/// How a character is framed: an asynchronous mode byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Format(u8);

impl Format {
    /// Clocks to a bit: 1, 16 or 64.
    fn clocks_per_bit(self) -> u8 {
        match self.0 & 0x03 {
            1 => 1,
            2 => 16,
            _ => 64,
        }
    }

    fn data_bits(self) -> u8 {
        5 + (self.0 >> 2 & 0x03)
    }

    fn has_parity(self) -> bool {
        self.0 & 0x10 != 0
    }

    /// The parity bit that goes with `data`.
    fn parity(self, data: u8) -> bool {
        let even = self.0 & 0x20 != 0;
        (data.count_ones() % 2 == 1) == even
    }

    /// Clocks of stop bit that the transmitter sends. The data sheet calls the
    /// code for none "invalid"; one is sent. At one clock to a bit, one and a
    /// half bits is rounded up.
    fn stop_clocks(self) -> u8 {
        let bit = self.clocks_per_bit();
        match self.0 >> 6 {
            0 | 1 => bit,
            2 => bit + bit.div_ceil(2),
            _ => 2 * bit,
        }
    }
}

/// A character on its way down a line.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Frame {
    /// The line's levels from the present bit on, lowest bit first.
    levels: u16,
    clocks_per_bit: u8,
    /// Clocks left of the present bit.
    bit_left: u8,
    /// Clocks left of the character, and how many of those are its stop bits.
    left: u16,
    stop: u8,
    data: u8,
}

impl Frame {
    pub(crate) fn new(data: u8, format: Format) -> Self {
        let bits = format.data_bits();
        let data = data & (0xFF >> (8 - bits));
        // A start bit, the data and then marks, for the stop bits.
        let mut levels = u16::from(data) << 1 | 0xFFFF << (bits + 1);
        if format.has_parity() && !format.parity(data) {
            levels &= !(1 << (bits + 1));
        }
        let clocks_per_bit = format.clocks_per_bit();
        let stop = format.stop_clocks();
        let bits_before_stop = 1 + bits + u8::from(format.has_parity());
        Self {
            levels,
            clocks_per_bit,
            bit_left: clocks_per_bit,
            left: u16::from(bits_before_stop) * u16::from(clocks_per_bit) + u16::from(stop),
            stop,
            data,
        }
    }

    pub(crate) fn level(&self) -> bool {
        self.levels & 1 != 0
    }

    /// One clock. Returns whether that was the character's last.
    pub(crate) fn clock(&mut self) -> bool {
        self.left -= 1;
        self.bit_left -= 1;
        if self.bit_left == 0 {
            self.bit_left = self.clocks_per_bit;
            self.levels = self.levels >> 1 | 0x8000;
        }
        self.left == 0
    }

    fn in_stop_bits(&self) -> bool {
        self.left <= u16::from(self.stop)
    }
}

/// The receiver's place in a character.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
struct Receiver {
    /// A mark has been seen since the last reset, so a space can be a start bit.
    line_proved: bool,
    /// The level at the last clock.
    was_high: bool,
    /// Bits still to sample, the start bit and one stop bit included. 0 if no
    /// character is coming in.
    bits_left: u8,
    /// Clocks until the next one is sampled.
    sample_in: u8,
    /// Data and parity bits sampled so far, the latest highest.
    sampled: u16,
    /// Characters in a row that were all space, stop bit included.
    blanks: u8,
}

/// The chip.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Usart8251a {
    expecting: Expecting,
    mode: u8,
    command: u8,
    /// The `PE`, `OE`, `FE` and break-detect status bits.
    flags: u8,
    /// Levels of the two inputs, `true` when asserted (low).
    cts: bool,
    dsr: bool,
    /// The character written and not yet on its way out.
    tx_buffer: Option<u8>,
    tx_frame: Option<Frame>,
    /// The transmitter was turned off mid-character with another written. Both
    /// still go out.
    tx_draining: bool,
    /// A break cut into the character being sent.
    tx_broken: bool,
    rx_buffer: u8,
    rx_ready: bool,
    receiver: Receiver,
}

impl Usart8251a {
    /// The chip as its `RESET` pin leaves it, with `CTS` and `DSR` not asserted.
    pub(crate) fn new() -> Self {
        Self {
            expecting: Expecting::Mode,
            mode: 0,
            command: 0,
            flags: 0,
            cts: false,
            dsr: false,
            tx_buffer: None,
            tx_frame: None,
            tx_draining: false,
            tx_broken: false,
            rx_buffer: 0,
            rx_ready: false,
            receiver: Receiver::default(),
        }
    }

    /// An internal reset, which is the `RESET` pin's but for the input pins.
    fn reset(&mut self) {
        *self = Self {
            cts: self.cts,
            dsr: self.dsr,
            ..Self::new()
        };
    }

    /// The framing in use, or `None` if the chip has not been programmed for
    /// asynchronous characters.
    pub(crate) fn format(&self) -> Option<Format> {
        (self.expecting == Expecting::Command && self.mode & 0x03 != 0).then_some(Format(self.mode))
    }

    /// Whether the chip asserts `RTS`.
    pub(crate) fn rts(&self) -> bool {
        self.command & REQUEST_TO_SEND != 0
    }

    /// Set the `CTS` input: `true` asserts it, which is a low level.
    pub(crate) fn set_cts(&mut self, asserted: bool) {
        let was_on = self.may_start_sending();
        self.cts = asserted;
        self.note_transmitter_off(was_on);
    }

    fn may_start_sending(&self) -> bool {
        self.command & TX_ENABLE != 0 && self.cts
    }

    /// A transmitter going off still sends what was written while it was on.
    fn note_transmitter_off(&mut self, was_on: bool) {
        if was_on
            && !self.may_start_sending()
            && self.tx_frame.is_some()
            && self.tx_buffer.is_some()
        {
            self.tx_draining = true;
        }
    }

    pub(crate) fn write_data(&mut self, value: u8) {
        self.tx_buffer = Some(value);
    }

    /// Read the received character. That makes room for the next.
    pub(crate) fn read_data(&mut self) -> u8 {
        self.rx_ready = false;
        self.rx_buffer
    }

    pub(crate) fn write_control(&mut self, value: u8) {
        match self.expecting {
            Expecting::Mode => {
                self.mode = value;
                self.expecting = match value & 0x83 {
                    0x00 => Expecting::SyncCharacters(2),
                    0x80 => Expecting::SyncCharacters(1),
                    _ => Expecting::Command,
                };
            }
            Expecting::SyncCharacters(2) => self.expecting = Expecting::SyncCharacters(1),
            Expecting::SyncCharacters(_) => self.expecting = Expecting::Command,
            Expecting::Command if value & INTERNAL_RESET != 0 => self.reset(),
            Expecting::Command => {
                let was_on = self.may_start_sending();
                self.command = value;
                self.note_transmitter_off(was_on);
                if value & ERROR_RESET != 0 {
                    self.flags &= !(PARITY_ERROR | OVERRUN_ERROR | FRAMING_ERROR);
                }
                if value & RX_ENABLE == 0 {
                    self.rx_ready = false;
                    self.receiver.bits_left = 0;
                }
            }
        }
    }

    pub(crate) fn read_status(&self) -> u8 {
        let bit = |is_set: bool, bit: u8| if is_set { bit } else { 0 };
        self.flags
            | bit(self.tx_buffer.is_none(), TX_READY)
            | bit(self.rx_ready, RX_READY)
            | bit(self.transmitter_empty(), TX_EMPTY)
            | bit(self.dsr, DATA_SET_READY)
    }

    /// Nothing to send: no character before its stop bits, and none waiting
    /// that the transmitter is free to take.
    fn transmitter_empty(&self) -> bool {
        let sending = self.tx_frame.is_some_and(|frame| !frame.in_stop_bits());
        let waiting = self.tx_buffer.is_some() && (self.may_start_sending() || self.tx_draining);
        !sending && !waiting
    }

    /// `TxD`: high for a mark.
    #[cfg(test)]
    fn txd(&self) -> bool {
        self.command & SEND_BREAK == 0 && self.tx_frame.is_none_or(|frame| frame.level())
    }

    /// Whether [`Self::transmit_clock`] would do anything.
    pub(crate) fn transmitting(&self) -> bool {
        self.tx_frame.is_some() || self.character_can_start()
    }

    fn character_can_start(&self) -> bool {
        self.tx_buffer.is_some()
            && self.format().is_some()
            && (self.may_start_sending() || self.tx_draining)
    }

    /// A falling edge of `TxC`. Returns the character whose last stop bit that
    /// ended, unless a break spoiled it.
    pub(crate) fn transmit_clock(&mut self) -> Option<u8> {
        let mut sent = None;
        if let Some(frame) = &mut self.tx_frame {
            self.tx_broken |= self.command & SEND_BREAK != 0;
            if frame.clock() {
                sent = (!self.tx_broken).then_some(frame.data);
                self.tx_frame = None;
            }
        }
        if self.tx_frame.is_none()
            && self.character_can_start()
            && let (Some(data), Some(format)) = (self.tx_buffer, self.format())
        {
            self.tx_buffer = None;
            self.tx_draining = false;
            self.tx_broken = false;
            self.tx_frame = Some(Frame::new(data, format));
        }
        sent
    }

    /// Whether a rising edge of `RxC` with the line at mark would do anything.
    pub(crate) fn receiving(&self) -> bool {
        self.format().is_some()
            && (self.receiver.bits_left != 0
                || !self.receiver.was_high
                || self.flags & BREAK_DETECT != 0)
    }

    /// A rising edge of `RxC`, with the level of `RxD`.
    pub(crate) fn receive_clock(&mut self, rxd: bool) {
        let Some(format) = self.format() else {
            return;
        };
        let was_high = std::mem::replace(&mut self.receiver.was_high, rxd);
        if rxd {
            self.receiver.line_proved = true;
            self.receiver.blanks = 0;
            self.flags &= !BREAK_DETECT;
        }
        if self.receiver.bits_left == 0 {
            let starts = was_high && !rxd && self.receiver.line_proved;
            if starts && self.command & RX_ENABLE != 0 {
                self.receiver.begin(format);
                // Half a bit on, the start bit is looked at again. There is no
                // half at one clock to a bit, so there it counts already.
                match format.clocks_per_bit() / 2 {
                    0 => self.receiver.bits_left -= 1,
                    half => self.receiver.sample_in = half,
                }
            }
            return;
        }
        self.receiver.sample_in -= 1;
        if self.receiver.sample_in != 0 {
            return;
        }
        self.receiver.sample_in = format.clocks_per_bit();
        let to_come = self.receiver.bits_left - 1;
        self.receiver.bits_left = to_come;
        let character_bits = format.data_bits() + u8::from(format.has_parity());
        if to_come == 0 {
            self.receive_character(format, rxd);
        } else if to_come == character_bits + 1 {
            // The middle of the start bit. A mark there was only noise.
            if rxd {
                self.receiver.bits_left = 0;
            }
        } else if rxd {
            self.receiver.sampled |= 1 << (character_bits - to_come);
        }
    }

    /// The stop bit has been sampled.
    fn receive_character(&mut self, format: Format, stop: bool) {
        let sampled = self.receiver.sampled;
        let data = sampled as u8 & (0xFF >> (8 - format.data_bits()));
        if self.rx_ready {
            self.flags |= OVERRUN_ERROR;
        }
        self.rx_buffer = data;
        self.rx_ready = true;
        if format.has_parity() {
            let parity = sampled >> format.data_bits() & 1 != 0;
            if parity != format.parity(data) {
                self.flags |= PARITY_ERROR;
            }
        }
        if !stop {
            self.flags |= FRAMING_ERROR;
            if sampled == 0 {
                // A second blank character running is a break. Until then this
                // space could be the next one's start bit.
                self.receiver.blanks += 1;
                if self.receiver.blanks == 2 {
                    self.flags |= BREAK_DETECT;
                } else {
                    self.receiver.begin(format);
                }
            }
        }
    }
}

impl Receiver {
    /// Get ready for a character whose start bit is next to be sampled.
    fn begin(&mut self, format: Format) {
        self.bits_left = 1 + format.data_bits() + u8::from(format.has_parity()) + 1;
        self.sample_in = format.clocks_per_bit();
        self.sampled = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 16 clocks to a bit, 8 data bits, no parity, one stop bit.
    const MODE_8N1: u8 = 0x4E;
    /// 16 clocks to a bit, 7 data bits, even parity, two stop bits.
    const MODE_7E2: u8 = 0xFA;
    /// Transmitter, receiver, `DTR` and `RTS` on.
    const ALL_ON: u8 = 0x27;

    fn programmed(mode: u8, command: u8) -> Usart8251a {
        let mut chip = Usart8251a::new();
        chip.set_cts(true);
        chip.write_control(mode);
        chip.write_control(command);
        chip
    }

    /// Hold the line at `level` for `clocks`.
    fn hold(chip: &mut Usart8251a, level: bool, clocks: u32) {
        for _ in 0..clocks {
            chip.receive_clock(level);
        }
    }

    /// Send a start bit, `bits` from the lowest up, and a mark.
    fn receive(chip: &mut Usart8251a, bits: u32, count: u32) {
        hold(chip, true, 16);
        hold(chip, false, 16);
        for bit in 0..count {
            hold(chip, bits >> bit & 1 != 0, 16);
        }
        hold(chip, true, 16);
    }

    #[test]
    fn a_character_goes_out_lowest_bit_first_between_start_and_stop() {
        let mut chip = programmed(MODE_7E2, ALL_ON);
        chip.write_data(0xC1); // 7 bits: $41, which has even parity already
        let mut levels = String::new();
        assert!(chip.txd(), "marking before the first clock");
        chip.transmit_clock();
        for _ in 0..11 {
            levels.push(if chip.txd() { '1' } else { '0' });
            for clock in 0..16 {
                let sent = chip.transmit_clock();
                assert_eq!(sent.is_some(), levels.len() == 11 && clock == 15);
            }
        }
        // Start, 1000001, even parity, two stop bits.
        assert_eq!(levels, "01000001011");
        assert!(!chip.transmitting());
    }

    /// Every framing gets every character across, at each clock rate.
    #[test]
    fn what_the_transmitter_sends_the_receiver_takes() {
        for mode in (0..=255_u8).filter(|mode| mode & 0x03 != 0) {
            let mut chip = programmed(mode, ALL_ON);
            let mask = 0xFF >> (3 - (mode >> 2 & 3));
            for data in [0x00, 0xFF, 0x55, 0x93] {
                chip.write_data(data);
                let mut sent = None;
                for _ in 0..64 * 13 {
                    chip.receive_clock(chip.txd());
                    sent = sent.or(chip.transmit_clock());
                }
                assert_eq!(sent, Some(data & mask), "mode {mode:02X}");
                assert_eq!(chip.read_status(), TX_READY | TX_EMPTY | RX_READY);
                assert_eq!(chip.read_data(), data & mask, "mode {mode:02X}");
            }
        }
    }

    /// The transmitter's half of the data sheet's page 23.
    #[test]
    fn cts_lets_go_of_characters_as_the_data_sheet_draws_it() {
        let mut chip = programmed(MODE_8N1, ALL_ON);
        assert_eq!(chip.read_status(), TX_READY | TX_EMPTY);
        chip.write_data(b'1');
        assert_eq!(chip.read_status(), 0);
        chip.transmit_clock();
        assert_eq!(chip.read_status(), TX_READY, "the buffer is free again");
        chip.write_data(b'2');
        chip.set_cts(false);
        let run = |chip: &mut Usart8251a| -> Vec<u8> {
            (0..1_000).filter_map(|_| chip.transmit_clock()).collect()
        };
        // Written before CTS went off, so it still goes.
        assert_eq!(run(&mut chip), b"12");
        chip.write_data(b'3');
        assert_eq!(chip.read_status(), TX_EMPTY, "held, and not counted");
        assert!(run(&mut chip).is_empty());
        chip.set_cts(true);
        assert_eq!(chip.read_status(), 0);
        assert_eq!(run(&mut chip), b"3");
        // The Tx Enable bit does the same.
        chip.write_control(ALL_ON & !TX_ENABLE);
        chip.write_data(b'4');
        assert!(run(&mut chip).is_empty());
        chip.write_control(ALL_ON);
        assert_eq!(run(&mut chip), b"4");
    }

    #[test]
    fn a_break_holds_the_line_low_and_spoils_the_character() {
        let mut chip = programmed(MODE_8N1, ALL_ON);
        chip.write_data(0xFF);
        for _ in 0..40 {
            chip.transmit_clock();
        }
        chip.write_control(ALL_ON | SEND_BREAK);
        assert!(!chip.txd());
        assert!((0..400).all(|_| chip.transmit_clock().is_none()));
        assert!(!chip.txd(), "a break lasts until software ends it");
        chip.write_control(ALL_ON);
        assert!(chip.txd());
    }

    #[test]
    fn an_unread_character_is_lost_to_the_next() {
        let mut chip = programmed(MODE_8N1, ALL_ON);
        receive(&mut chip, u32::from(b'A'), 8);
        assert_eq!(chip.read_status() & 0x3A, RX_READY);
        receive(&mut chip, u32::from(b'B'), 8);
        assert_eq!(chip.read_status() & 0x3A, RX_READY | OVERRUN_ERROR);
        assert_eq!(chip.read_data(), b'B');
        assert_eq!(chip.read_status() & 0x3A, OVERRUN_ERROR);
        chip.write_control(ALL_ON | ERROR_RESET);
        assert_eq!(chip.read_status() & 0x3A, 0);
    }

    #[test]
    fn bad_parity_is_flagged_and_the_character_still_arrives() {
        let mut chip = programmed(MODE_7E2, ALL_ON);
        receive(&mut chip, 0x41, 8);
        assert_eq!(chip.read_status() & 0x3A, RX_READY);
        assert_eq!(chip.read_data(), 0x41);
        receive(&mut chip, 0x41 | 0x80, 8);
        assert_eq!(chip.read_status() & 0x3A, RX_READY | PARITY_ERROR);
        assert_eq!(chip.read_data(), 0x41);
    }

    /// The receiver's half of the data sheet's page 23.
    #[test]
    fn two_blank_characters_running_are_a_break() {
        let mut chip = programmed(MODE_8N1, ALL_ON);
        hold(&mut chip, true, 1);
        hold(&mut chip, false, 9 * 16 + 9);
        assert_eq!(chip.read_status() & 0x7A, RX_READY | FRAMING_ERROR);
        assert_eq!(chip.read_data(), 0);
        hold(&mut chip, false, 10 * 16 - 1);
        assert_eq!(chip.read_status() & 0x7A, FRAMING_ERROR);
        hold(&mut chip, false, 1);
        let broken = BREAK_DETECT | FRAMING_ERROR;
        assert_eq!(chip.read_status() & 0x7A, broken | RX_READY);
        chip.read_data();
        hold(&mut chip, false, 1_000);
        assert_eq!(chip.read_status() & 0x7A, broken, "one break, not many");
        hold(&mut chip, true, 1);
        assert_eq!(chip.read_status() & 0x7A, FRAMING_ERROR);
        receive(&mut chip, 0x5A, 8);
        assert_eq!(chip.read_data(), 0x5A, "and then it carries on");
    }

    #[test]
    fn noise_shorter_than_half_a_bit_is_not_a_start_bit() {
        let mut chip = programmed(MODE_8N1, ALL_ON);
        hold(&mut chip, true, 4);
        hold(&mut chip, false, 8);
        hold(&mut chip, true, 400);
        assert_eq!(chip.read_status() & 0x3A, 0);
    }

    #[test]
    fn a_line_low_since_reset_is_not_a_character() {
        let mut chip = programmed(MODE_8N1, ALL_ON);
        hold(&mut chip, false, 1_000);
        assert_eq!(chip.read_status() & 0x7A, 0);
        receive(&mut chip, 0x33, 8);
        assert_eq!(chip.read_data(), 0x33);
    }

    #[test]
    fn a_receiver_that_is_off_hears_nothing() {
        let mut chip = programmed(MODE_8N1, ALL_ON & !RX_ENABLE);
        receive(&mut chip, 0x33, 8);
        assert_eq!(chip.read_status() & 0x3A, 0);
        chip.write_control(ALL_ON);
        receive(&mut chip, 0x33, 8);
        assert_eq!(chip.read_status() & 0x3A, RX_READY);
        chip.write_control(ALL_ON & !RX_ENABLE);
        assert_eq!(chip.read_status() & 0x3A, 0);
    }

    /// The data sheet's sequence for a chip in an unknown state.
    #[test]
    fn three_zeros_and_a_reset_lead_back_to_the_mode_byte() {
        for written_before in 0..4 {
            let mut chip = Usart8251a::new();
            for value in [MODE_8N1, ALL_ON, ALL_ON].iter().take(written_before) {
                chip.write_control(*value);
            }
            for value in [0, 0, 0, INTERNAL_RESET] {
                chip.write_control(value);
            }
            assert_eq!(chip.expecting, Expecting::Mode);
            assert!(!chip.rts());
            chip.write_control(MODE_8N1);
            chip.write_control(ALL_ON);
            assert_eq!(chip.format(), Some(Format(MODE_8N1)));
            assert!(chip.rts());
        }
    }
}
