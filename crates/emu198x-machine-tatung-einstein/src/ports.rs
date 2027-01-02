//! The RS-232 and printer sockets, and what can be plugged into them.
//!
//! The wiring is from the circuit diagram in Tatung's *Einstein Hardware
//! Manual* (drawing 85-4584-7, issue 2) and its §§3.2.10 and 3.2.11.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use super::CPU_CLOCK_HZ;
use super::pio::Pio;
use super::usart::{Frame, Usart8251a};

/// The 8251 (I060) and its RS-232 socket (M013).
///
/// The socket has `TxD`, `RxD`, `RTS`, `CTS` and ground. `DTR` and `DSR` reach
/// line buffers but no connector, and the chip's ready outputs go nowhere, so
/// it can't interrupt. Each input comes through an MC1489 receiver. One with
/// nothing plugged in reads as a space on a control line, so `CTS` is not
/// asserted and the chip sends nothing, and as a mark on `RxD`.
///
/// The device at the far end always has the chip's speed and framing. It sends
/// only while the Einstein asserts `RTS`.
#[derive(Serialize, Deserialize)]
pub(crate) struct SerialPort {
    chip: Usart8251a,
    /// Characters the far end has still to send.
    incoming: VecDeque<u8>,
    incoming_frame: Option<Frame>,
    /// What the far end has received. The host takes it away.
    #[serde(skip)]
    received: Vec<u8>,
    /// Whether there is a far end. It belongs to the session, not the machine.
    #[serde(skip)]
    connected: bool,
}

impl SerialPort {
    pub(crate) fn new() -> Self {
        Self {
            chip: Usart8251a::new(),
            incoming: VecDeque::new(),
            incoming_frame: None,
            received: Vec::new(),
            connected: false,
        }
    }

    /// The port as the X-TAL MOS sets it at power-on.
    pub(crate) fn as_the_mos_sets_it() -> Self {
        let mut port = Self::new();
        port.chip.write_control(0xCE);
        port.chip.write_control(0x27);
        port
    }

    pub(crate) fn connect(&mut self, connected: bool) {
        self.connected = connected;
        self.chip.set_cts(connected);
        if !connected {
            self.incoming.clear();
            self.incoming_frame = None;
        }
    }

    pub(crate) fn connected(&self) -> bool {
        self.connected
    }

    pub(crate) fn queue(&mut self, bytes: &[u8]) {
        self.incoming.extend(bytes);
    }

    pub(crate) fn queued(&self) -> usize {
        self.incoming.len()
    }

    pub(crate) fn take_received(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.received)
    }

    /// A0 picks the control register.
    pub(crate) fn read(&mut self, port: u8) -> u8 {
        if port & 1 == 0 {
            self.chip.read_data()
        } else {
            self.chip.read_status()
        }
    }

    pub(crate) fn write(&mut self, port: u8, value: u8) {
        if port & 1 == 0 {
            self.chip.write_data(value);
        } else {
            self.chip.write_control(value);
        }
    }

    /// Pulses from CTC channels 0 and 1, which clock the two directions. The
    /// receive clock is inverted on its way, so both act as a pulse ends.
    pub(crate) fn clock(&mut self, transmit: u32, receive: u32) {
        for _ in 0..transmit {
            if !self.chip.transmitting() {
                break;
            }
            self.received.extend(self.chip.transmit_clock());
        }
        for _ in 0..receive {
            self.start_incoming();
            if self.incoming_frame.is_none() && !self.chip.receiving() {
                break;
            }
            let level = self.incoming_frame.is_none_or(|frame| frame.level());
            self.chip.receive_clock(level);
            if self.incoming_frame.as_mut().is_some_and(Frame::clock) {
                self.incoming_frame = None;
            }
        }
    }

    fn start_incoming(&mut self) {
        if self.incoming_frame.is_none()
            && self.chip.rts()
            && let Some(format) = self.chip.format()
            && let Some(byte) = self.incoming.pop_front()
        {
            self.incoming_frame = Some(Frame::new(byte, format));
        }
    }
}

/// The printer's bits of port `$20`.
const BUSY: u8 = 0x04;
const PAPER_EMPTY: u8 = 0x08;
const NO_ERROR: u8 = 0x10;

/// T-states the printer is busy with a byte. Tatung's manual gives no figure;
/// this is the "5 kbytes/sec" of the *Service Manual MPS 1230* (Commodore,
/// 1989, appendix C), a Centronics printer of the time.
const PRINTER_BUSY_TSTATES: u16 = (CPU_CLOCK_HZ / 5_000) as u16;

/// A Centronics printer that takes every byte strobed into it.
#[derive(Default)]
struct Printer {
    offline: bool,
    printed: Vec<u8>,
}

/// The Z80 PIO (I063), with its port A on the printer socket (M001).
///
/// A monostable turns each rise of `ARDY` into `STROBE`. The printer's `ACK`
/// drives `ASTB`, whose rising edge interrupts. `BUSY`, `PE` and `ERROR` are
/// read on port `$20`; with no printer all three read high.
///
/// Port B goes to the user socket (M002). Nothing can be plugged in there, so
/// its inputs read high.
#[derive(Serialize, Deserialize)]
pub(crate) struct ParallelPorts {
    pio: Pio,
    /// T-states until the printer acknowledges the byte in hand, or 0.
    busy: u16,
    /// The printer belongs to the session, not the machine.
    #[serde(skip)]
    printer: Option<Printer>,
}

impl ParallelPorts {
    pub(crate) fn new() -> Self {
        Self {
            pio: Pio::new(),
            busy: 0,
            printer: None,
        }
    }

    /// The ports as the X-TAL MOS sets them at power-on.
    pub(crate) fn as_the_mos_sets_them() -> Self {
        let mut ports = Self::new();
        for (port, value) in [(1, 0x10), (3, 0x12), (1, 0x0F), (1, 0x87)] {
            ports.write(port, value);
        }
        ports
    }

    /// Plug in a printer, or unplug it. Neither disturbs one already there.
    pub(crate) fn connect_printer(&mut self, connected: bool) {
        if !connected {
            self.printer = None;
            self.busy = 0;
        } else if self.printer.is_none() {
            self.printer = Some(Printer::default());
        }
    }

    pub(crate) fn set_printer_offline(&mut self, offline: bool) {
        if let Some(printer) = &mut self.printer {
            printer.offline = offline;
        }
    }

    pub(crate) fn take_printed(&mut self) -> Vec<u8> {
        self.printer
            .as_mut()
            .map(|printer| std::mem::take(&mut printer.printed))
            .unwrap_or_default()
    }

    /// Port `$20`'s bits 2 to 4.
    pub(crate) fn printer_status(&self) -> u8 {
        match &self.printer {
            None => BUSY | PAPER_EMPTY | NO_ERROR,
            Some(printer) if printer.offline || self.busy != 0 => BUSY | NO_ERROR,
            Some(_) => NO_ERROR,
        }
    }

    /// A0 picks the control register, and A1 picks port B.
    pub(crate) fn read(&mut self, port: u8) -> u8 {
        let (value, strobe) = self.pio.read(usize::from(port >> 1 & 1), port & 1 != 0);
        if strobe {
            self.strobe();
        }
        value
    }

    pub(crate) fn write(&mut self, port: u8, value: u8) {
        if self
            .pio
            .write(usize::from(port >> 1 & 1), port & 1 != 0, value)
        {
            self.strobe();
        }
    }

    /// A busy printer misses the strobe, and the byte.
    fn strobe(&mut self) {
        if let Some(printer) = &mut self.printer
            && !printer.offline
            && self.busy == 0
        {
            printer.printed.push(self.pio.port_a());
            self.busy = PRINTER_BUSY_TSTATES;
        }
    }

    /// T-states sure to pass before the printer acknowledges a byte.
    pub(crate) fn quiet_tstates(&self) -> u64 {
        match self.busy {
            0 => u64::MAX,
            tstates => u64::from(tstates - 1),
        }
    }

    pub(crate) fn run(&mut self, tstates: u32) {
        if self.busy == 0 {
            return;
        }
        if u32::from(self.busy) > tstates {
            self.busy -= tstates as u16;
            return;
        }
        self.busy = 0;
        if self
            .printer
            .as_ref()
            .is_some_and(|printer| !printer.offline)
        {
            self.pio.strobe_port_a();
        }
    }

    pub(crate) fn pio(&self) -> &Pio {
        &self.pio
    }

    pub(crate) fn pio_mut(&mut self) -> &mut Pio {
        &mut self.pio
    }
}
