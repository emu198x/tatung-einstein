//! Zilog Z80 PIO, the Z8420 parallel input/output controller.
//!
//! Nothing here belongs to the Einstein, so this can become a crate of its own
//! when a second machine needs the chip.
//!
//! Written from Zilog's *Z80 PIO User's Manual*: chapter 4 for the control
//! words, chapter 5 for the handshake, chapter 6 for interrupts.
//!
//! # What is left out
//!
//! - **The input half of mode 2**, which needs port B's strobe.
//! - **Waiting for the clock.** `RDY` moves with the access that causes it, not
//!   on the next falling edge of the clock.

use serde::{Deserialize, Serialize};

/// What the next control word is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Expecting {
    ControlWord,
    Directions,
    Mask,
}

const OUTPUT: u8 = 0;
const INPUT: u8 = 1;
const BIDIRECTIONAL: u8 = 2;
const CONTROL: u8 = 3;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Port {
    mode: u8,
    expecting: Expecting,
    output: u8,
    /// The input register of modes 1 and 2.
    input: u8,
    /// Mode 3: a 1 makes a line an input.
    directions: u8,
    vector: u8,
    interrupt_enabled: bool,
    /// Mode 3: every watched line must be active, not just one.
    all_lines: bool,
    /// Mode 3: a line is active when high.
    active_high: bool,
    /// Mode 3: a 0 watches a line.
    mask: u8,
    /// Mode 3: the watched lines were active when last looked at.
    matched: bool,
    requested: bool,
    in_service: bool,
}

impl Port {
    /// A port as power-on leaves it. The vector is not reset, and the manual
    /// does not say what the input register holds: nothing has ever been
    /// strobed in, so here it is the level of lines nothing drives.
    fn new() -> Self {
        Self {
            mode: INPUT,
            expecting: Expecting::ControlWord,
            output: 0,
            input: 0xFF,
            directions: 0xFF,
            vector: 0,
            interrupt_enabled: false,
            all_lines: false,
            active_high: false,
            mask: 0xFF,
            matched: false,
            requested: false,
            in_service: false,
        }
    }

    /// The levels on the port's lines when nothing outside drives them.
    fn lines(&self) -> u8 {
        match self.mode {
            OUTPUT => self.output,
            CONTROL => self.output | self.directions,
            _ => 0xFF,
        }
    }

    fn write_control(&mut self, value: u8) {
        match std::mem::replace(&mut self.expecting, Expecting::ControlWord) {
            Expecting::Directions => self.directions = value,
            Expecting::Mask => self.mask = value,
            Expecting::ControlWord if value & 0x01 == 0 => self.vector = value,
            Expecting::ControlWord => match value & 0x0F {
                0x0F => {
                    self.mode = value >> 6;
                    if self.mode == CONTROL {
                        self.expecting = Expecting::Directions;
                    }
                }
                0x07 => {
                    self.interrupt_enabled = value & 0x80 != 0;
                    self.all_lines = value & 0x40 != 0;
                    self.active_high = value & 0x20 != 0;
                    if value & 0x10 != 0 {
                        self.requested = false;
                        self.expecting = Expecting::Mask;
                    }
                }
                // The enable flip-flop alone.
                0x03 => self.interrupt_enabled = value & 0x80 != 0,
                _ => {}
            },
        }
        self.look_at_lines();
    }

    fn read(&self) -> u8 {
        match self.mode {
            OUTPUT | CONTROL => self.lines(),
            _ => self.input,
        }
    }

    /// Mode 3's interrupt, which comes when the watched lines start to match.
    fn look_at_lines(&mut self) {
        let active = if self.active_high {
            self.lines()
        } else {
            !self.lines()
        };
        let watched = !self.mask;
        let matches = self.mode == CONTROL
            && self.expecting == Expecting::ControlWord
            && watched != 0
            && if self.all_lines {
                active & watched == watched
            } else {
                active & watched != 0
            };
        if matches && !self.matched {
            self.requested = true;
        }
        self.matched = matches;
    }
}

/// The chip. Port 0 is A, which has the higher priority.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Pio {
    ports: [Port; 2],
}

impl Pio {
    /// The chip as power-on leaves it. It has no reset pin.
    pub(crate) fn new() -> Self {
        Self {
            ports: [Port::new(), Port::new()],
        }
    }

    /// The levels on port A's lines.
    pub(crate) fn port_a(&self) -> u8 {
        self.ports[0].lines()
    }

    /// Read a port's data. The control registers can't be read, and leave the
    /// bus alone. Returns whether `ARDY` rose, as well.
    pub(crate) fn read(&self, port: usize, control: bool) -> (u8, bool) {
        if control {
            return (0xFF, false);
        }
        let chosen = &self.ports[port];
        (chosen.read(), port == 0 && chosen.mode == INPUT)
    }

    /// Write a port's data or control register. Returns whether `ARDY` rose.
    /// It falls and rises again if it was high already.
    pub(crate) fn write(&mut self, port: usize, control: bool, value: u8) -> bool {
        let chosen = &mut self.ports[port];
        if control {
            chosen.write_control(value);
            return false;
        }
        chosen.output = value;
        chosen.look_at_lines();
        port == 0 && matches!(chosen.mode, OUTPUT | BIDIRECTIONAL)
    }

    /// A rising edge of `ASTB`, with the lines as the outside leaves them.
    pub(crate) fn strobe_port_a(&mut self) {
        let port = &mut self.ports[0];
        if port.mode == CONTROL {
            return;
        }
        if port.mode == INPUT {
            port.input = 0xFF;
        }
        port.requested = true;
    }

    /// Whether the chip would pull `/INT` low, given its `IEI` pin high.
    pub(crate) fn interrupt(&self) -> bool {
        self.requesting_port().is_some()
    }

    fn requesting_port(&self) -> Option<usize> {
        for (index, port) in self.ports.iter().enumerate() {
            if port.in_service {
                return None;
            }
            if port.requested && port.interrupt_enabled {
                return Some(index);
            }
        }
        None
    }

    /// The chip's `IEO` pin, given its `IEI` pin high.
    pub(crate) fn lets_others_interrupt(&self) -> bool {
        !self.interrupt() && !self.ports.iter().any(|port| port.in_service)
    }

    /// Accept the chip's interrupt and return its vector.
    pub(crate) fn acknowledge(&mut self) -> u8 {
        let Some(index) = self.requesting_port() else {
            return 0xFF;
        };
        let port = &mut self.ports[index];
        port.requested = false;
        port.in_service = true;
        port.vector
    }

    /// The Z80 has fetched a `RETI` and nothing above the chip took it.
    pub(crate) fn reti(&mut self) {
        if let Some(port) = self.ports.iter_mut().find(|port| port.in_service) {
            port.in_service = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn control(pio: &mut Pio, port: usize, words: &[u8]) {
        for &word in words {
            assert!(!pio.write(port, true, word));
        }
    }

    #[test]
    fn output_mode_raises_ready_and_the_strobe_interrupts() {
        let mut pio = Pio::new();
        assert!(!pio.write(0, false, 0x55), "input mode after power-on");
        control(&mut pio, 0, &[0x10, 0x0F, 0x87]);
        assert_eq!(pio.port_a(), 0x55, "the register was loaded beforehand");
        assert!(pio.write(0, false, 0x41));
        assert!(pio.write(0, false, 0x42), "and again, without a strobe");
        assert_eq!((pio.port_a(), pio.read(0, false)), (0x42, (0x42, false)));
        assert!(!pio.interrupt());
        pio.strobe_port_a();
        assert!(pio.interrupt() && !pio.lets_others_interrupt());
        assert_eq!(pio.acknowledge(), 0x10);
        pio.strobe_port_a();
        assert!(!pio.interrupt() && !pio.lets_others_interrupt());
        pio.reti();
        assert!(pio.interrupt(), "the second request waited for the RETI");
    }

    #[test]
    fn a_request_waits_for_the_enable_and_a_mask_word_drops_it() {
        let mut pio = Pio::new();
        control(&mut pio, 0, &[0x0F]);
        pio.strobe_port_a();
        assert!(!pio.interrupt() && pio.lets_others_interrupt());
        control(&mut pio, 0, &[0x83]);
        assert!(pio.interrupt());
        control(&mut pio, 0, &[0x97, 0xFF]);
        assert!(!pio.interrupt());
    }

    #[test]
    fn control_mode_mixes_inputs_and_outputs_and_watches_for_a_change() {
        let mut pio = Pio::new();
        // Lines 4 to 7 are inputs, which nothing drives.
        control(&mut pio, 1, &[0x12, 0xCF, 0xF0]);
        assert!(!pio.write(1, false, 0x05));
        assert_eq!(pio.read(1, false).0, 0xF5);
        // Interrupt when lines 0 and 1 are both high.
        control(&mut pio, 1, &[0xF7, 0xFC]);
        assert!(!pio.interrupt());
        pio.write(1, false, 0x03);
        assert_eq!(pio.acknowledge(), 0x12);
        pio.reti();
        pio.write(1, false, 0x07);
        assert!(!pio.interrupt(), "still true, so no new request");
        pio.write(1, false, 0x01);
        pio.write(1, false, 0x03);
        assert!(pio.interrupt());
    }

    #[test]
    fn port_a_goes_before_port_b() {
        let mut pio = Pio::new();
        control(&mut pio, 0, &[0x10, 0x0F, 0x87]);
        control(&mut pio, 1, &[0x12, 0xCF, 0x00, 0xB7, 0xFE]);
        pio.write(1, false, 0x01);
        pio.strobe_port_a();
        assert_eq!(pio.acknowledge(), 0x10);
        assert!(!pio.interrupt(), "B waits for A's handler");
        pio.reti();
        assert_eq!(pio.acknowledge(), 0x12);
    }
}
