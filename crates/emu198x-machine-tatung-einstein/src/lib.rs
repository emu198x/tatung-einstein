//! Tatung Einstein TC-01 machine wiring.
//!
//! Fresh-write against the workspace pin-driven bus pattern (RULES.md
//! rule 6). The donor at `Emu198x-Oldest/crates/emu198x-machine-tatung-einstein`
//! used the deprecated `emu_core::Bus` callback and could not port
//! directly; this file uses it as a system spec — memory map, ROM page-out,
//! AY-driven keyboard, I/O port routing — but the
//! wiring is written against [`emu198x_zilog_z80::Z80`]'s public pin fields
//! and `bus_request()` collapse.
//!
//! # The Tatung Einstein TC-01
//!
//! The Einstein (1984) is a UK-designed Z80-based home computer with
//! built-in floppy drive and CP/M as the primary OS — sold mainly into
//! the UK and German education / small-business markets. Same chip
//! stack as MSX (Z80 + TMS9918 + AY-3-8910) but no PPI: the keyboard
//! row select goes through AY port A instead.
//!
//! - **CPU:** Z80A @ 4 MHz (faster than the 3.58 MHz TMS9918-family
//!   standard)
//! - **VDP:** TMS9918A (16 KB VRAM)
//! - **PSG:** AY-3-8910 @ 2 MHz (CPU ÷ 2) — consumed via our
//!   `gi-ay-3-8910` crate (same silicon)
//! - **RAM:** 64 KB
//! - **ROM:** 8 KB X-TAL MOS fitted, in a window decoding the lower 32 KB
//!   (pageable) — [HW §1.2.1, §3.2.2]
//! - **CTC:** Z80 CTC at ports `$28-$2F`, clocked at 4 MHz with 2 MHz on the
//!   first three trigger inputs
//! - **Floppy:** WD1770 at ports `$18-$1B`, drive select at `$23`
//!
//! # Memory map
//!
//! The **lower 32 KB** (`$0000-$7FFF`) returns ROM at reset, decoded on A15
//! with A14 selecting one of two ROM devices [HW §3.2.2]. 8 KB is the ROM
//! *fitted*; 32 KB is the space *decoded* [HW §1.2.1] — they are different
//! facts. **Every access to port `$24`** (read or write) toggles the ROM in
//! and out, leaving the 64 KB RAM visible underneath — the MOS uses this to
//! copy the ROM into RAM. Writes always land in RAM regardless of the
//! ROM-page state [HW §3.2.2].
//!
//! A *read* of `$24` toggles too. The manual's text says only that addressing an
//! output port does it, but its circuit diagram clocks the latch from the port
//! decode alone, with neither `RD` nor `WR`.
//!
//! # Sources
//!
//! - **[HW]** — Tatung EINSTEIN TC01 Service Manual. Section numbers below
//!   refer to it. Held for private reference only: it is named here by title
//!   alone, with no link, filename or identifier, and must stay that way.
//!
//! # I/O map
//!
//! The Einstein decodes the whole port space into blocks, and the manual
//! documents every one [HW §3.2.3-3.2.4]. Our summary of what it assigns:
//!
//! | Block | Device |
//! |---|---|
//! | `$00-$07` | PSG |
//! | `$08-$0F` | VDP |
//! | `$10-$17` | PCI (serial) |
//! | `$18-$1F` | FDC |
//! | `$20` | keyboard-interrupt mask |
//! | `$21` | ADC-interrupt mask |
//! | `$22` | ALPH |
//! | `$23` | drive select |
//! | `$24` | ROM page |
//! | `$25` | fire-button-interrupt mask |
//! | `$26-$27` | unused |
//! | `$28-$2F` | CTC |
//! | `$30-$37` | PIO |
//! | `$38-$3F` | ADC |
//!
//! Every port below sits in its documented block. ⚠ **ALPH (`$22`) is not
//! implemented.** The ADC block (`$38-$3F`) is implemented as an ADC0844 at
//! `$38` only.
//!
//! ⚠ An earlier version of this comment claimed `$24` was the only port
//! address printed anywhere in the manual, and marked the rest
//! corroborated-from-MAME. That was wrong, and instructively so: the signal
//! names it listed as evidence — `KYBDINTMSK`, `ADCINTMSK`, `DRSEL`, `VDP`,
//! `FDC`, `PSG`, `CTC` — are the device names the decode documentation
//! assigns. OCR had dropped the addresses beside them, so the surviving half
//! read as prose.
//!
//! | Port  | R/W   | Function                                       |
//! |-------|-------|------------------------------------------------|
//! | `$02` | read  | AY data read                                   |
//! | `$02` | write | AY register select (address latch)             |
//! | `$03` | write | AY data write                                  |
//! | `$08` | r/w   | VDP data                                       |
//! | `$09` | r/w   | VDP control / status                           |
//! | `$10` | r/w   | 8251A data, and at each even port to `$16`     |
//! | `$11` | r/w   | 8251A status / control, at each odd one        |
//! | `$18-$1B` | r/w | WD1770 floppy controller                     |
//! | `$20` | read  | Fire buttons, printer status, modifier keys; clears the keyboard interrupt |
//! | `$20` | write | Keyboard interrupt mask (bit 0: 0 = enabled)   |
//! | `$21` | write | ADC interrupt mask (bit 0: 0 = enabled)        |
//! | `$23` | write | Floppy drive / side select                     |
//! | `$24` | r/w   | ROM-bank toggle (read or write flips it)       |
//! | `$25` | write | Fire-button interrupt mask (bit 0: 0 = enabled) |
//! | `$28-$2F` | r/w | Z80 CTC channels 0-3, twice over             |
//! | `$30` | r/w   | PIO port A data: the printer                   |
//! | `$31` | write | PIO port A control                             |
//! | `$32` | r/w   | PIO port B data: the user socket               |
//! | `$33` | write | PIO port B control                             |
//! | `$38` | r/w   | ADC result / start a conversion                |
//!
//! Tatung's *BASIC Reference Manual* lists the same ports under `INP`. The PIO
//! answers again at `$34-$37`.
//!
//! # Tape
//!
//! The TC01 has no cassette interface. Tatung's hardware manual lists every
//! socket in §1.2.1 and appendix C, and none is for tape; its circuit diagram
//! has no tape circuit; and *An Introduction to the Tatung Einstein* says it
//! "uses disc storage only". The later Einstein 256 has a cassette input.
//!
//! # Keyboard
//!
//! 8 × 8 matrix, active-low, hung off the AY-3-8910's I/O ports: the MOS
//! drives the row-select lines on **port A** (R14, output) and reads the
//! column data back on **port B** (R15, input). A key also requests an
//! interrupt, masked by `$20` bit 0 and cleared by reading `$20`; that read
//! also returns the GRAPH/CTRL/SHIFT modifier keys on bits 5-7. The X-TAL MOS
//! 1.2 leaves the interrupt masked and polls the matrix.
//!
//! # Interrupts
//!
//! In order of priority [HW §3.2.8]. A request holds off everything below it.
//!
//! | Source | IM 2 vector | Masked by |
//! |---|---|---|
//! | Keyboard | `$08` | `$20` bit 0 |
//! | CTC channels 0-3 | the vector written to channel 0, plus 0, 2, 4, 6 | the chip |
//! | ADC, conversion finished | `$0A` | `$21` bit 0 |
//! | PIO ports A and B | the vector written to each | the chip |
//! | Either fire button held | `$0C` | `$25` bit 0 |
//!
//! The CTC and PIO supply their own vectors. A 74LS148 priority encoder makes
//! the others: on the manual's circuit diagram its outputs `A2 A1 A0` drive
//! `D3 D2 D1` through a buffer whose other inputs are grounded, and keyboard,
//! ADC and fire button feed its inputs 3, 2 and 1.
//! The X-TAL MOS 1.2 lays out its table at `$FB00` to match: four CTC entries
//! from `$00`, four spare ones, then the PIO's from `$10`. MAME uses `$F7`,
//! `$FB` and `$FD` instead, which the encoder can't produce, and which point at
//! nothing in the MOS's table.
//!
//! # Clock model
//!
//! Einstein's Z80A runs at **4 MHz**, faster than the 3.58 MHz the rest
//! of the TMS9918 family uses. The VDP is fed through an **exact-Hz
//! accumulator** — 5.369318 MHz dot clock against the 4 MHz CPU, ≈1.342
//! dots/T-state — not the integer 3:2 (=1.5) counter the 3.58 MHz
//! machines share. With 3:2 the CPU effectively ran at ~3.58 MHz (≈11 %
//! slow); the exact ratio keeps it at its true 4 MHz. A frame is one
//! VDP raster (the VDP free-runs and is the timing anchor), same model
//! as the Memotech MTX (the other 4 MHz TMS9918 machine). PSG ticks
//! every other T-state for the CPU ÷ 2 = 2 MHz AY clock.

use emu198x_gi_ay_3_8910::{Ay3_8910, AyWriteRecord, AyWriteWatch};
use emu198x_ti_tms9918::{Tms9918, VdpRegion};
use emu198x_western_digital_wd1770::{Disk, HeadTiming, RecordedSector, Wd1770};
use emu198x_z80_cadence::Z80Machine;
use emu198x_zilog_z80::{BusOp, Z80};
use emu198x_zilog_z80_ctc::Ctc;
use format198x_amstrad_cpc_dsk::{ContainerTrack, DiskImage, DiskSector, DiskTrack};
use serde::{Deserialize, Serialize};

mod before_ctc;
mod before_heads;
mod before_ports;
mod pio;
mod ports;
mod timer;
mod usart;
pub use before_ctc::EinsteinBeforeCtc;
pub use before_heads::EinsteinBeforeHeads;
pub use before_ports::EinsteinBeforePorts;
use ports::{ParallelPorts, SerialPort};
use timer::CounterTimer;

// Einstein's Z80A runs at 4 MHz; the TMS9918A dot clock is 5.369318 MHz.
// That ratio (≈1.342, *not* 3:2) is what makes the Einstein different from
// the 3.58 MHz TMS9918 machines — feeding the VDP through an exact-Hz
// accumulator instead of the integer 3:2 counter keeps the CPU at its true
// 4 MHz instead of the ~3.58 MHz the 3:2 approximation produced. Same model
// as the Memotech MTX (the other 4 MHz TMS9918 machine in the fleet).
const CPU_CLOCK_HZ: i64 = 4_000_000;
const VDP_CLOCK_HZ: i64 = 5_369_318;

const AY_CLOCK_HZ: u32 = 2_000_000;
const AY_SAMPLE_RATE: u32 = 48_000;
const AY_SAMPLES_PER_FRAME: usize = 1024;

/// Drives the WD1770 can select.
const DRIVES: usize = 4;

/// Recorded status for a CRC error, in `ST1` and `ST2`.
const DATA_ERROR: u8 = 0x20;
/// Recorded status for a deleted-data mark, in `ST2`.
const CONTROL_MARK: u8 = 0x40;

/// Number of keyboard matrix rows.
pub const NUM_KEY_ROWS: usize = 8;

/// A modifier key read on `$20` bits 5-7 (active low). The value is the
/// status-byte bit it clears when held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modifier {
    /// GRAPH — `$20` bit 5.
    Graph = 0x20,
    /// CTRL — `$20` bit 6.
    Control = 0x40,
    /// SHIFT — `$20` bit 7.
    Shift = 0x80,
}

/// ADC0844 4-channel 8-bit ADC — the Einstein's analogue-joystick port at I/O
/// `$38`. A write selects the channel/mode (`data & 0x0f`); a read returns the
/// conversion. Channels 1-4 carry joystick 1 X/Y and joystick 2 X/Y. The
/// single-ended modes (`$04`-`$07`) read one channel; the differential and
/// pseudo-differential modes combine a pair. Decode adapted from MAME's
/// `adc0844` device.
///
/// A write starts a conversion, and `INTR` marks its end until the next read or
/// write. The service manual puts the conversion at under 40 µs (§1.2.1); like
/// MAME, this takes all 40.
#[derive(Clone, Serialize, Deserialize)]
struct Adc0844 {
    /// Channel inputs `[joy1 X, joy1 Y, joy2 X, joy2 Y]`, 8-bit, centre `0x80`.
    channels: [u8; 4],
    /// Selected channel / mode — the low nibble of the last `$38` write.
    channel: u8,
    /// T-states until the conversion under way ends, or 0.
    converting: u8,
    /// The last conversion's result.
    result: u8,
    /// The `INTR` pin, asserted.
    finished: bool,
}

/// T-states an ADC0844 conversion takes: 40 µs.
const CONVERSION_TSTATES: u8 = 160;

impl Adc0844 {
    fn new() -> Self {
        Self {
            channels: [0x80; 4],
            channel: 0x0F,
            converting: 0,
            result: 0,
            finished: false,
        }
    }

    fn write(&mut self, data: u8) {
        self.channel = data & 0x0F;
        self.converting = CONVERSION_TSTATES;
        self.finished = false;
    }

    fn read(&mut self) -> u8 {
        self.finished = false;
        self.result
    }

    fn run(&mut self, tstates: u32) {
        if self.converting == 0 {
            return;
        }
        if u32::from(self.converting) > tstates {
            self.converting -= tstates as u8;
        } else {
            self.converting = 0;
            self.result = self.convert();
            self.finished = true;
        }
    }

    fn convert(&self) -> u8 {
        let ch = |i: usize| i32::from(self.channels[i]);
        let clamp = |v: i32| u8::try_from(v.clamp(0, 0xFF)).unwrap_or(0xFF);
        match self.channel {
            // Differential pairs.
            0x00 | 0x08 => clamp(0xFF - (ch(1) - ch(0))),
            0x01 | 0x09 => clamp(0xFF - (ch(0) - ch(1))),
            0x02 | 0x0A => clamp(0xFF - (ch(3) - ch(2))),
            0x03 | 0x0B => clamp(0xFF - (ch(2) - ch(3))),
            // Single-ended channels 1-4.
            0x04 => self.channels[0],
            0x05 => self.channels[1],
            0x06 => self.channels[2],
            0x07 => self.channels[3],
            // Pseudo-differential (against channel 4).
            0x0C => clamp(0xFF - (ch(3) - ch(0))),
            0x0D => clamp(0xFF - (ch(3) - ch(1))),
            0x0E => clamp(0xFF - (ch(3) - ch(2))),
            _ => 0x00,
        }
    }
}

/// Saves the boxed RAM exactly as the plain array was saved.
mod boxed_ram {
    use serde::{Deserializer, Serializer};
    use serde_big_array::BigArray;

    pub fn serialize<S: Serializer>(ram: &[u8; 65536], serializer: S) -> Result<S::Ok, S::Error> {
        BigArray::serialize(ram, serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Box<[u8; 65536]>, D::Error> {
        BigArray::deserialize(deserializer).map(Box::new)
    }
}

/// The devices that can interrupt the Z80, highest priority first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Device {
    Keyboard,
    Ctc,
    Adc,
    Pio,
    FireButton,
}

/// Tatung Einstein TC-01 machine.
///
/// CPU, VDP, PSG, FDC (with any inserted disks), RAM, ROM, and the keyboard /
/// joystick / paging state all carry live state and serialise. `io_trace` and
/// `ay_watch` are host-side debug buffers, not machine state, so they are
/// skipped and default to disarmed on restore.
#[derive(Serialize, Deserialize)]
pub struct Einstein {
    cpu: Z80,
    vdp: Tms9918,
    psg: Ay3_8910,
    rom: Vec<u8>,
    /// On the heap: a debug build copies a machine several times to load a
    /// saved state, and 64 KB each time overflows a 2 MB stack on Windows.
    #[serde(with = "boxed_ram")]
    ram: Box<[u8; 65536]>,
    /// `$0000-$7FFF` returns ROM at reset [HW §3.2.2 — A15 gating]; any
    /// access to `$24` toggles this and exposes the 64 KB RAM underneath.
    rom_paged_in: bool,
    /// 8×8 keyboard matrix, active-low (a pressed key clears its bit).
    keyboard: [u8; NUM_KEY_ROWS],
    /// Modifier keys read on port `$20` bits 5-7 (GRAPH/CTRL/SHIFT),
    /// active low. These sit outside the scanned matrix.
    extra_keys: u8,
    /// Whether the keyboard interrupt is enabled ($20 bit 0 = 0 enables).
    kbd_int_enabled: bool,
    /// Keyboard interrupt request, raised by the per-frame scan when a key
    /// is down and cleared when software reads $20. The mask does not clear it.
    kbd_int_pending: bool,
    /// Whether the ADC interrupt is enabled ($21 bit 0 = 0 enables).
    adc_int_enabled: bool,
    /// Whether the fire-button interrupt is enabled ($25 bit 0 = 0 enables).
    fire_int_enabled: bool,
    /// Z80 CTC at ports $28-$2F.
    ctc: CounterTimer,
    /// The last opcode fetch was an `ED` prefix, so a `4D` next is a `RETI`.
    prev_opcode_ed: bool,
    /// WD1770 floppy controller at ports $18-$1B (drive select at $23).
    fdc: Wd1770,
    /// ADC0844 analogue joystick port at `$38` (joystick X/Y axes).
    adc: Adc0844,
    /// Joystick fire buttons `[joy1, joy2]`, read on port `$20` bits 0-1
    /// (active low).
    fire: [bool; 2],
    cpu_tstates: u64,
    /// The cadence driver's half-cycle phase; a restore lands on a T-state
    /// boundary, so it is not part of the snapshot.
    #[serde(skip)]
    cadence_hc: u64,
    /// Whether the VDP raster wrapped during the T-state just ticked.
    /// `tick_chips` overwrites it every T-state and `run_frame` reads it
    /// to pace the frame, so it never outlives one T-state and is not
    /// part of the snapshot.
    #[serde(skip)]
    vdp_frame_wrapped: bool,
    /// VDP dot-clock accumulator (in CPU-Hz units). Each T-state adds
    /// [`VDP_CLOCK_HZ`]; every [`CPU_CLOCK_HZ`] accumulated ticks the VDP
    /// one dot — an exact 5.369318 MHz : 4 MHz ratio.
    vdp_accum: i64,
    psg_phase: u8,
    frame_count: u64,
    /// Where the heads of the drives that aren't selected are.
    heads: DriveHeads,
    /// The 8251 and its RS-232 socket, at ports $10-$17.
    serial: SerialPort,
    /// The Z80 PIO at ports $30-$37, and the printer socket.
    parallel: ParallelPorts,
    /// When `Some`, every I/O port access is appended here (debug trace).
    #[serde(skip)]
    io_trace: Option<Vec<IoEvent>>,
    /// When `Some`, every write to the PSG data port ($03) is captured
    /// for the shared `watch_ay_*` tools. Host-side debug only, not
    /// part of the snapshot.
    #[serde(skip)]
    ay_watch: Option<AyWriteWatch>,
}

/// Give the floppy controller a WD1770's motor and head times. The MOS needs
/// them: after a seek it accepts only a status showing the motor up to speed.
///
/// The built-in 3" drives have one head, and the side-select line is optional
/// [HW §1.2.1, §3.2.6]. *Elite* loads only from a drive that ignores it. A disk
/// image with two sides gets a drive with two heads.
///
/// Saved states leave all this out.
fn fit_drives(fdc: &mut Wd1770) {
    fdc.set_head_timing(HeadTiming::wd1770((CPU_CLOCK_HZ / 1000) as u32));
    fdc.set_one_headed_drives(true);
}

/// Where each drive left its head. The controller knows only the selected one's.
///
/// The MOS remembers a track for each drive at `$FB58`. It puts that in the
/// track register before each transfer, and seeks only if it isn't the track it
/// wants, so a head has to stay put while another drive's moves.
#[derive(Clone, Default, Serialize, Deserialize)]
struct DriveHeads {
    /// The drive `$23` selects, or `None` if it selects none. Then the
    /// controller's steps reach no drive.
    selected: Option<u8>,
    /// Each drive's track. The selected drive's is out of date.
    tracks: [u8; DRIVES],
}

impl DriveHeads {
    /// One head for all the drives, as the controller has by itself.
    fn shared(fdc: &Wd1770) -> Self {
        Self {
            selected: Some(fdc.drive() as u8),
            tracks: [fdc.head_track(); DRIVES],
        }
    }

    /// Write the drive-select bits of `$23`.
    fn select(&mut self, fdc: &mut Wd1770, bits: u8) {
        if let Some(drive) = self.selected {
            self.tracks[usize::from(drive)] = fdc.head_track();
        }
        self.selected = (0..DRIVES as u8).rev().find(|d| bits & (1 << d) != 0);
        if let Some(drive) = self.selected.map(usize::from) {
            fdc.set_drive(drive);
            fdc.set_head_track(self.tracks[drive]);
        }
    }
}

fn new_fdc() -> Wd1770 {
    let mut fdc = Wd1770::default();
    fit_drives(&mut fdc);
    fdc
}

impl Einstein {
    /// Create a new PAL Einstein TC-01 with the given 8 KB X-TAL MOS ROM.
    #[must_use]
    pub fn new(rom: Vec<u8>) -> Self {
        Self {
            cpu: Z80::new(),
            vdp: Tms9918::new(VdpRegion::Pal),
            psg: Ay3_8910::new(AY_CLOCK_HZ, AY_SAMPLE_RATE, AY_SAMPLES_PER_FRAME),
            rom,
            ram: Box::new([0; 65536]),
            rom_paged_in: true,
            keyboard: [0xFF; NUM_KEY_ROWS],
            extra_keys: 0xFF,
            kbd_int_enabled: false,
            kbd_int_pending: false,
            adc_int_enabled: false,
            fire_int_enabled: false,
            ctc: CounterTimer::new(),
            prev_opcode_ed: false,
            fdc: new_fdc(),
            adc: Adc0844::new(),
            fire: [false; 2],
            cpu_tstates: 0,
            cadence_hc: 0,
            vdp_frame_wrapped: false,
            vdp_accum: 0,
            psg_phase: 0,
            frame_count: 0,
            heads: DriveHeads::default(),
            serial: SerialPort::new(),
            parallel: ParallelPorts::new(),
            io_trace: None,
            ay_watch: None,
        }
    }

    /// Re-apply what a saved state does not carry: the floppy controller's
    /// motor and head times, and how far round the disk has turned. Call after
    /// deserialising.
    ///
    /// What is plugged into the serial and printer sockets isn't saved either.
    /// Call [`Self::connect_serial_line`] and [`Self::connect_printer`] as well,
    /// even to say there is nothing.
    pub fn finish_restore(&mut self) {
        fit_drives(&mut self.fdc);
        self.fdc.set_disk_position(self.cpu_tstates);
    }

    /// Run one frame and return T-states consumed.
    /// Retain the VDP completion outcome rather than counting a timeout.
    pub fn run_native_frame(&mut self) -> (u64, bool) {
        let before = self.frame_count;
        let ticks = self.run_frame();
        (ticks, self.frame_count != before)
    }

    pub fn run_frame(&mut self) -> u64 {
        // A held key sets the request latch, whether or not it is masked. The
        // board does that on every system clock; once a frame stands in here.
        if self.keyboard.iter().any(|&row| row != 0xFF) {
            self.kbd_int_pending = true;
        }
        // Run until the VDP completes a frame. The VDP is the timing anchor
        // (it free-runs its scanline counter), so a frame is exactly one
        // TMS9918 raster — and the CPU fits its true 4 MHz worth of T-states
        // into it, not the ~3.58 MHz the old fixed T-state budget implied.
        // Same VDP-frame-driven loop as the Memotech MTX.
        let start = self.cpu_tstates;
        // Defensive cap (~2× a PAL frame at 4 MHz) so a misbehaving VDP can't
        // spin forever.
        let cap = start + 160_000;
        let mut frame_complete = false;
        while !frame_complete && self.cpu_tstates < cap {
            self.run_ahead(cap - self.cpu_tstates);
            frame_complete = self.vdp_frame_wrapped;
        }
        if frame_complete {
            self.frame_count += 1;
        }
        self.settle();
        self.cpu_tstates - start
    }

    /// Give the CTC the clocks it is owed, and the 8251 the CTC's.
    fn settle(&mut self) {
        self.ctc.settle();
        let [transmit, receive] = self.ctc.take_serial_clocks();
        self.serial.clock(transmit, receive);
    }

    /// Advance one Z80 T-state. The cadence — two CPU half-cycles, the
    /// interrupt pin fed before each — is `emu198x-z80-cadence`'s; the chips
    /// below tick once per T-state after the CPU, as the hand-rolled loop
    /// always had them. Whether the VDP raster wrapped is left in
    /// `vdp_frame_wrapped` for `run_frame`.
    fn tick_tstate(&mut self) {
        self.advance_tstates(1);
    }

    /// Advance up to `limit` T-states, and at least one: the Z80 alone until
    /// the VDP could finish a frame or a chip could interrupt, or until it uses
    /// a port, accepts an interrupt or ends a handler. The chips then catch up
    /// with it. The result is the same as that many [`Self::tick_tstate`]s.
    fn run_ahead(&mut self, limit: u64) {
        let quiet = self.quiet_tstates().min(limit);
        if quiet == 0 || self.cadence_hc % 2 != 0 {
            self.tick_tstate();
            return;
        }
        self.feed_interrupt_pins();
        let end = 2 * quiet;
        let mut ran = 0;
        while ran < end {
            let left = u32::try_from(end - ran).unwrap_or(u32::MAX);
            let (half_cycles, request) = self.cpu.run_to_bus(left);
            ran += u64::from(half_cycles);
            let reaches_a_chip = match request {
                None | Some(BusOp::MemWrite) => false,
                // Only the RETI that `handle_bus` watches for.
                Some(BusOp::MemRead) => {
                    self.prev_opcode_ed && self.cpu.m1 && self.mem_read(self.cpu.addr) == 0x4D
                }
                Some(BusOp::IoRead | BusOp::IoWrite | BusOp::IntAck) => true,
            };
            if reaches_a_chip {
                let half_cycle = ran - 1;
                self.catch_up((half_cycle / 2) as u32);
                self.cadence_hc += half_cycle + 1;
                self.handle_bus(request);
                // The rest of this T-state, as the cadence has it.
                if half_cycle % 2 == 0 {
                    self.advance_halfcycles(1);
                } else {
                    self.tick_chips();
                }
                return;
            }
            self.handle_bus(request);
        }
        self.catch_up(quiet as u32);
        self.cadence_hc += 2 * quiet;
    }

    /// How many T-states can pass before the one in which the VDP could
    /// finish a frame, or the CTC, ADC or PIO interrupt.
    fn quiet_tstates(&self) -> u64 {
        let dots = i64::from(self.vdp.quiet_dots());
        let vdp = (((dots + 1) * CPU_CLOCK_HZ - 1 - self.vdp_accum) / VDP_CLOCK_HZ) as u64;
        let adc = match self.adc.converting {
            0 => u64::MAX,
            tstates => u64::from(tstates - 1),
        };
        vdp.min(adc)
            .min(self.parallel.quiet_tstates())
            .min(u64::from(self.ctc.quiet_clocks()))
    }

    /// The device whose interrupt the Z80 sees: the first in the chain that is
    /// asking, unless one above it is being serviced.
    fn interrupting_device(&self) -> Option<Device> {
        if self.kbd_int_enabled && self.kbd_int_pending {
            Some(Device::Keyboard)
        } else if self.ctc.interrupt() {
            Some(Device::Ctc)
        } else if !self.ctc.lets_others_interrupt() {
            None
        } else if self.adc_int_enabled && self.adc.finished {
            Some(Device::Adc)
        } else if self.parallel.pio().interrupt() {
            Some(Device::Pio)
        } else if !self.parallel.pio().lets_others_interrupt() {
            None
        } else if self.fire_int_enabled && self.fire.contains(&true) {
            Some(Device::FireButton)
        } else {
            None
        }
    }

    /// Bring the chips up to the Z80, `tstates` ahead of them.
    fn catch_up(&mut self, tstates: u32) {
        self.fdc.run(tstates);
        self.ctc.pass(tstates);
        self.adc.run(tstates);
        self.parallel.run(tstates);
        let accum = self.vdp_accum + i64::from(tstates) * VDP_CLOCK_HZ;
        self.vdp_accum = accum % CPU_CLOCK_HZ;
        self.vdp_frame_wrapped = self.vdp.run((accum / CPU_CLOCK_HZ) as u32);
        let psg = u32::from(self.psg_phase) + tstates;
        self.psg_phase = (psg % 2) as u8;
        self.psg.run(psg / 2);
        self.cpu_tstates += u64::from(tstates);
    }

    fn handle_bus(&mut self, request: Option<BusOp>) {
        match request {
            Some(BusOp::MemRead) => {
                let byte = self.mem_read(self.cpu.addr);
                self.cpu.data_in = byte;
                // The CTC and PIO watch opcode fetches for RETI, `ED 4D`. It
                // ends the handler of the one higher in the chain.
                if self.cpu.m1 {
                    if self.prev_opcode_ed && byte == 0x4D {
                        if self.ctc.in_service() {
                            self.ctc.reti();
                        } else {
                            self.parallel.pio_mut().reti();
                        }
                    }
                    self.prev_opcode_ed = byte == 0xED;
                }
            }
            Some(BusOp::MemWrite) => {
                self.mem_write(self.cpu.addr, self.cpu.data);
            }
            Some(BusOp::IoRead) => {
                let io_port = (self.cpu.addr & 0xFF) as u8;
                let io_pc = self.cpu.regs.pc;
                let io_val = self.io_read(self.cpu.addr);
                self.cpu.data_in = io_val;
                if let Some(trace) = &mut self.io_trace {
                    trace.push(IoEvent {
                        pc: io_pc,
                        port: io_port,
                        value: io_val,
                        write: false,
                    });
                }
            }
            Some(BusOp::IoWrite) => {
                if let Some(trace) = &mut self.io_trace {
                    trace.push(IoEvent {
                        pc: self.cpu.regs.pc,
                        port: (self.cpu.addr & 0xFF) as u8,
                        value: self.cpu.data,
                        write: true,
                    });
                }
                self.io_write(self.cpu.addr, self.cpu.data);
            }
            Some(BusOp::IntAck) => {
                self.cpu.data_in = match self.interrupting_device() {
                    Some(Device::Keyboard) => 0x08,
                    Some(Device::Ctc) => self.ctc.acknowledge(),
                    Some(Device::Adc) => 0x0A,
                    Some(Device::Pio) => self.parallel.pio_mut().acknowledge(),
                    Some(Device::FireButton) => 0x0C,
                    // The request went away before the Z80 answered it.
                    None => 0xFF,
                };
            }
            None => {}
        }
    }

    fn mem_read(&self, addr: u16) -> u8 {
        // The ROM window is the LOWER 32K, decoded on A15 — not the low 8K.
        // Tatung TC01 service manual §3.2.2: "Gating of the top address line
        // A15 with a latched ROM signal allows the lower 32k of DRAM to be
        // effectively replaced by ROM", with two ROM devices (I023, I024)
        // selected by A14.
        //
        // 8K is the ROM *fitted* (§1.2.1: "8k ROM with expansion for up to 32k
        // internally"); 32K is the space *decoded*. Those are different facts
        // and this function used to conflate them, returning RAM for
        // $2000-$7FFF while the hardware asserts a ROM chip select there.
        if self.rom_paged_in && addr < 0x8000 {
            // ⚠ What an address inside the window but beyond the fitted image
            // returns is NOT documented. An 8K device in a socket decoded
            // across 16K would mirror; an unpopulated second socket leaves the
            // bus undriven. Both are plausible and neither is stated, so this
            // returns $FF and the ambiguity is recorded rather than hidden.
            self.rom.get(addr as usize).copied().unwrap_or(0xFF)
        } else {
            self.ram[addr as usize]
        }
    }

    fn mem_write(&mut self, addr: u16, value: u8) {
        // Writes always go to RAM, even with ROM paged in (so the
        // initial RAM clear can populate $0000-$1FFF before page-out).
        self.ram[addr as usize] = value;
    }

    /// Refresh the AY port B input from the keyboard matrix. The MOS
    /// drives the row-select lines on AY port A (R14, active low) and
    /// reads the column data on port B (R15); the column byte is the AND
    /// of every selected row's bits (a pressed key reads 0).
    fn refresh_keyboard(&mut self) {
        let line = self.psg.port_a_output();
        let mut columns = 0xFFu8;
        for (row, &keys) in self.keyboard.iter().enumerate() {
            if line & (1 << row) == 0 {
                columns &= keys;
            }
        }
        self.psg.set_port_b_input(columns);
    }

    // TC01 Hardware Manual §§3.2.4 and 3.2.6: SFTRST resets both chips.
    fn reset_sound_and_disk_controller(&mut self) {
        self.psg.reset();
        // The WD177x datasheet specifies a Restore after the reset pulse.
        self.fdc.reset();
    }

    fn io_read(&mut self, port: u16) -> u8 {
        match port as u8 {
            0x00 | 0x01 | 0x04 | 0x05 => {
                self.reset_sound_and_disk_controller();
                0xff
            }
            0x02 => {
                // AY data read. The keyboard hangs off the AY's I/O ports
                // (port A = row select, port B = column data), so refresh
                // port B from the matrix before the read resolves R15.
                self.refresh_keyboard();
                self.psg.read_data()
            }
            0x08 => self.vdp.read_data(),
            0x09 => self.vdp.read_status(),
            port @ 0x10..=0x17 => {
                self.settle();
                self.serial.read(port)
            }
            0x18..=0x1B => self.fdc.read((port & 0x03) as u8),
            // $20: reading clears the keyboard interrupt and returns the
            // joystick fire buttons (bits 0-1), printer status (bits 2-4)
            // and the GRAPH/CTRL/SHIFT modifier keys (bits 5-7, active
            // low).
            0x20 => {
                self.kbd_int_pending = false;
                let mut data = 0x03 | self.parallel.printer_status() | (self.extra_keys & 0xE0);
                // Fire buttons are active low: joystick 1 on bit 0, joystick 2
                // on bit 1.
                if self.fire[0] {
                    data &= !0x01;
                }
                if self.fire[1] {
                    data &= !0x02;
                }
                data
            }
            0x23 => 0x00,
            // ADC0844 analogue joystick read ($38) — the last conversion.
            0x38 => self.adc.read(),
            // Reading $24 toggles the ROM in/out of $0000-$1FFF, exactly like
            // writing it — the MOS uses this to read RAM beneath the ROM.
            0x24 => {
                self.rom_paged_in = !self.rom_paged_in;
                0xFF
            }
            port @ 0x28..=0x2F => self.ctc.read(port & 0x03),
            port @ 0x30..=0x37 => self.parallel.read(port),
            _ => 0xFF,
        }
    }

    fn io_write(&mut self, port: u16, value: u8) {
        match port as u8 {
            // AY register select on $02 write, data write on $03 (the AY
            // data *read* is on $02). A2 is ignored for the reset ports.
            0x00 | 0x01 | 0x04 | 0x05 => self.reset_sound_and_disk_controller(),
            0x02 => self.psg.select_register(value),
            0x03 => {
                if let Some(w) = &mut self.ay_watch {
                    w.record(self.cpu.regs.pc, self.psg.selected_register(), value);
                }
                self.psg.write_data(value);
            }
            0x08 => self.vdp.write_data(value),
            0x09 => self.vdp.write_control(value),
            port @ 0x10..=0x17 => {
                self.settle();
                self.serial.write(port, value);
            }
            0x18..=0x1B => self.fdc.write((port & 0x03) as u8, value),
            // $20 bit 0 masks the keyboard interrupt (0 = enabled).
            0x20 => self.kbd_int_enabled = value & 0x01 == 0,
            // $21 and $25 do the same for the ADC and the fire buttons.
            0x21 => self.adc_int_enabled = value & 0x01 == 0,
            0x25 => self.fire_int_enabled = value & 0x01 == 0,
            // $24 toggles the ROM bank at $0000-$1FFF between ROM and RAM.
            0x24 => self.rom_paged_in = !self.rom_paged_in,
            // Drive/side select latch: bits 0-3 pick a drive, bit 4 the side.
            // (MAME `einstein_state::drsel_w`.)
            0x23 => {
                self.heads.select(&mut self.fdc, value);
                self.fdc.set_side(value & 0x10);
            }
            port @ 0x28..=0x2F => self.ctc.write(port & 0x03, value),
            port @ 0x30..=0x37 => self.parallel.write(port, value),
            // ADC0844 channel/mode select, which starts a conversion.
            0x38 => self.adc.write(value),
            _ => {}
        }
    }

    /// Framebuffer (ARGB32).
    #[must_use]
    pub fn framebuffer(&self) -> &[u32] {
        self.vdp.framebuffer()
    }

    /// Framebuffer width.
    #[must_use]
    pub fn framebuffer_width(&self) -> u32 {
        self.vdp.framebuffer_width()
    }

    /// Framebuffer height.
    #[must_use]
    pub fn framebuffer_height(&self) -> u32 {
        self.vdp.framebuffer_height()
    }

    /// Observe one byte on the Z80 bus without side effects.
    #[must_use]
    pub fn peek(&self, addr: u16) -> u8 {
        self.mem_read(addr)
    }

    /// Insert a disk image (a flat, side-interleaved sector dump) into a drive
    /// (0-3) for the WD1770 to read, with the given geometry. The MOS boots to
    /// its `Ready` prompt with no disk; supply one to load an OS from it.
    pub fn insert_disk(
        &mut self,
        drive: usize,
        data: Vec<u8>,
        sectors_per_track: usize,
        sector_size: usize,
        sides: usize,
    ) {
        // Derive the track count from the image size and the rest of the
        // geometry (the flat dump is track-major, side-interleaved).
        let bytes_per_track = sectors_per_track * sector_size;
        let tracks = if bytes_per_track == 0 || sides == 0 {
            0
        } else {
            data.len() / (bytes_per_track * sides)
        };
        self.fdc.insert_disk(
            drive,
            Disk::new(data, tracks, sides, sectors_per_track, sector_size),
        );
    }

    /// Insert a disk from a CPCEMU standard or extended `.DSK` image (the
    /// container the Einstein TOSEC / MAME `einstein_flop` disks ship in) into
    /// a drive (0-3). Returns an error if the bytes are not a recognised DSK.
    ///
    /// Einstein disks are mostly 40 tracks of ten 512-byte sectors, with IDs 0
    /// to 9. Copy-protected and copied ones can have any IDs, sizes and marks,
    /// which the disk keeps.
    pub fn insert_cpc_dsk(&mut self, drive: usize, dsk: &[u8]) -> Result<(), String> {
        let disk = parse_cpc_dsk(dsk)?;
        self.fdc.insert_disk(drive, disk);
        Ok(())
    }

    /// Check that bytes are a CPCEMU standard or extended `.DSK` image.
    ///
    /// This lets a runtime validate media before firmware has been supplied,
    /// without constructing a throwaway machine merely to reach the parser.
    pub fn validate_cpc_dsk(dsk: &[u8]) -> Result<(), String> {
        parse_cpc_dsk(dsk).map(drop)
    }

    /// Remove and return the disk in one of the four WD1770 drive positions.
    pub fn eject_disk(&mut self, drive: usize) -> Option<Disk> {
        self.fdc.eject_disk(drive)
    }

    /// The disk in a drive (0-3) as an extended CPCEMU `.DSK` image, with
    /// everything the machine has written to it.
    ///
    /// The image holds every sector the disk does, with its ID, size,
    /// deleted-data mark and CRC errors. A sector or track the controller is
    /// still writing is there as it was before the write, because the
    /// controller puts it on the disk in one go at the end.
    ///
    /// # Errors
    ///
    /// Fails if the drive is empty, or if the disk holds something a `.DSK`
    /// image can't: more than 29 sectors on a track, or CRC errors in both
    /// fields of one sector.
    pub fn export_cpc_dsk(&self, drive: usize) -> Result<Vec<u8>, String> {
        let disk = self.disk(drive).ok_or("no disk in the drive")?;
        encode_cpc_dsk(disk)
    }

    /// A newly formatted disk, as an extended CPCEMU `.DSK` image: 40 tracks of
    /// ten 512-byte sectors with IDs 0 to 9, filled with `$E5`. XtalDOS's
    /// `BACKUP` formats a disk this way, and then adds the system. This one has
    /// no system on it, so it holds files but can't start the machine.
    ///
    /// # Errors
    ///
    /// Passes on the encoder's error, which this layout doesn't cause.
    pub fn blank_cpc_dsk() -> Result<Vec<u8>, String> {
        let data = vec![0xE5; 40 * 10 * 512];
        encode_cpc_dsk(&Disk::new(data, 40, 1, 10, 512).with_first_sector_id(0))
    }

    /// Set the write-protect tab of the disk in a drive (0-3). A disk goes in
    /// with it off. Does nothing if the drive is empty.
    pub fn set_write_protected(&mut self, drive: usize, protected: bool) {
        if let Some(disk) = self.fdc.eject_disk(drive) {
            self.fdc.insert_disk(drive, disk.write_protected(protected));
        }
    }

    /// Take the disks out of another machine's drives and put them in the same
    /// drives of this one, as they are. A drive that is empty there is left
    /// alone here.
    pub fn take_disks_from(&mut self, other: &mut Self) {
        for drive in 0..DRIVES {
            if let Some(disk) = other.fdc.eject_disk(drive) {
                self.fdc.insert_disk(drive, disk);
            }
        }
    }

    /// Inspect the parsed disk mounted in one of the four WD1770 positions.
    #[must_use]
    pub fn disk(&self, drive: usize) -> Option<&Disk> {
        self.fdc.disk(drive)
    }

    /// Plug a Centronics printer into the printer socket, or unplug it. A new
    /// machine has none.
    pub fn connect_printer(&mut self, connected: bool) {
        self.parallel.connect_printer(connected);
    }

    /// Turn the printer off line, or back on. Off line it is busy and takes
    /// nothing. Does nothing without a printer.
    pub fn set_printer_offline(&mut self, offline: bool) {
        self.parallel.set_printer_offline(offline);
    }

    /// Take the bytes printed since the last call.
    pub fn take_printed(&mut self) -> Vec<u8> {
        self.parallel.take_printed()
    }

    /// Plug a cable into the RS-232 socket, or unplug it. A new machine has
    /// none, and then the 8251 sends nothing: see `CTS`, which the device at
    /// the far end asserts for as long as it is there.
    ///
    /// The far end always has the speed and framing the 8251 is set to.
    pub fn connect_serial_line(&mut self, connected: bool) {
        self.settle();
        self.serial.connect(connected);
    }

    /// Whether a cable is plugged into the RS-232 socket.
    #[must_use]
    pub fn serial_line_connected(&self) -> bool {
        self.serial.connected()
    }

    /// Queue bytes for the far end of the serial line to send. Each takes its
    /// time on the line, and starts only while the Einstein asserts `RTS`. The
    /// MOS does that from power-on, whether or not a program is listening.
    /// Returns `false`, and queues nothing, when no cable is plugged in.
    pub fn queue_serial_input(&mut self, bytes: &[u8]) -> bool {
        if self.serial.connected() {
            self.settle();
            self.serial.queue(bytes);
        }
        self.serial.connected()
    }

    /// Bytes queued by [`Self::queue_serial_input`] that have not yet started
    /// on the line.
    #[must_use]
    pub fn serial_input_pending(&self) -> usize {
        self.serial.queued()
    }

    /// Take the bytes the far end of the serial line has received since the
    /// last call.
    pub fn drain_serial_output(&mut self) -> Vec<u8> {
        self.settle();
        self.serial.take_received()
    }

    /// Press a key at the given (row, column).
    pub fn press_key(&mut self, row: usize, col: u8) {
        if row < self.keyboard.len() && col < 8 {
            self.keyboard[row] &= !(1 << col);
        }
    }

    /// Release a key at the given (row, column).
    pub fn release_key(&mut self, row: usize, col: u8) {
        if row < self.keyboard.len() && col < 8 {
            self.keyboard[row] |= 1 << col;
        }
    }

    /// Hold or release a modifier key read on `$20` bits 5-7 (active low):
    /// GRAPH (bit 5), CTRL (bit 6), SHIFT (bit 7). The BREAK key itself is in
    /// the scanned matrix at row 0, column 0 (`press_key(0, 0)`), so a
    /// Ctrl-BREAK disk boot holds [`Modifier::Control`], presses BREAK with
    /// `press_key(0, 0)`, then releases BREAK while keeping CTRL held long
    /// enough for the MOS to sample port `$20`.
    pub fn set_modifier(&mut self, modifier: Modifier, held: bool) {
        let bit = modifier as u8;
        if held {
            self.extra_keys &= !bit;
        } else {
            self.extra_keys |= bit;
        }
    }

    /// Whether a modifier key is currently held. Mirrors [`set_modifier`] for
    /// inspection and host-side input wiring; reads the active-low `$20` bits
    /// 5-7 the MOS polls.
    ///
    /// [`set_modifier`]: Self::set_modifier
    #[must_use]
    pub fn modifier_held(&self, modifier: Modifier) -> bool {
        self.extra_keys & (modifier as u8) == 0
    }

    /// Set an analogue-joystick axis. `channel` 0-3 is joystick 1 X, joystick 1
    /// Y, joystick 2 X, joystick 2 Y; `value` is the 8-bit pot position
    /// (`0x80` = centre). Read back through the ADC0844 at `$38`. Out-of-range
    /// channels are ignored.
    pub fn set_adc_channel(&mut self, channel: u8, value: u8) {
        if let Some(slot) = self.adc.channels.get_mut(channel as usize) {
            *slot = value;
        }
    }

    /// Set a joystick fire button (`port` 1 or 2, `true` = pressed). Read on
    /// port `$20` bit 0 (joystick 1) / bit 1 (joystick 2), active low.
    /// Out-of-range ports clamp to the valid pair.
    pub fn set_fire_button(&mut self, port: u8, pressed: bool) {
        self.fire[usize::from(port.clamp(1, 2) - 1)] = pressed;
    }

    /// The 8-bit pot value latched on an ADC channel (0-3), or 0 for an
    /// out-of-range channel. For inspection and host-side input wiring.
    #[must_use]
    pub fn adc_channel(&self, channel: u8) -> u8 {
        self.adc
            .channels
            .get(channel as usize)
            .copied()
            .unwrap_or(0)
    }

    /// CPU reference.
    #[must_use]
    pub fn cpu(&self) -> &Z80 {
        &self.cpu
    }

    /// CPU mutable reference.
    pub fn cpu_mut(&mut self) -> &mut Z80 {
        &mut self.cpu
    }

    /// The Z80 CTC at ports `$28-$2F`.
    #[must_use]
    pub fn ctc(&self) -> &Ctc {
        self.ctc.chip()
    }

    /// VDP reference.
    #[must_use]
    pub fn vdp(&self) -> &Tms9918 {
        &self.vdp
    }

    /// Drain accumulated PSG audio samples for the most recent frame.
    ///
    /// Always a whole frame, silence included — see #934. Trimming
    /// trailing zeros made a quiet frame contribute nothing at all, so a
    /// capture of a silent machine wrote a WAV with no samples and an MP4
    /// with no streams, both reported as success.
    pub fn take_audio_buffer(&mut self) -> Vec<f32> {
        let mut out = vec![0.0_f32; AY_SAMPLES_PER_FRAME];
        self.psg.end_frame(&mut out);
        out
    }

    /// `true` if the X-TAL MOS ROM is currently visible at
    /// `$0000-$1FFF`.
    #[must_use]
    pub fn rom_paged_in(&self) -> bool {
        self.rom_paged_in
    }

    /// CPU T-states executed since power-on.
    #[must_use]
    pub fn cpu_tstates(&self) -> u64 {
        self.cpu_tstates
    }

    /// Frame count since power-on.
    #[must_use]
    pub fn frame_count(&self) -> u64 {
        self.frame_count
    }

    /// Start (or restart) capturing PSG register writes for `watch_ay_*`.
    /// Returns the log capacity (max records before writes are dropped).
    pub fn start_ay_write_watch(&mut self) -> u32 {
        let watch = AyWriteWatch::new();
        let cap = watch.cap() as u32;
        self.ay_watch = Some(watch);
        cap
    }

    /// Stop capturing PSG writes and drop the log.
    pub fn stop_ay_write_watch(&mut self) {
        self.ay_watch = None;
    }

    /// Captured PSG writes since the last `start_ay_write_watch`, or
    /// `None` when the watch is disarmed.
    #[must_use]
    pub fn ay_write_watch_records(&self) -> Option<&[AyWriteRecord]> {
        self.ay_watch.as_ref().map(AyWriteWatch::records)
    }

    /// Drop captured PSG writes while leaving the watch armed.
    pub fn clear_ay_write_watch_records(&mut self) {
        if let Some(w) = &mut self.ay_watch {
            w.clear();
        }
    }
}

impl Z80Machine for Einstein {
    fn hc(&self) -> u64 {
        self.cadence_hc
    }

    fn hc_mut(&mut self) -> &mut u64 {
        &mut self.cadence_hc
    }

    // The VDP is not re-denominated to half-cycles as the Sega machines' is,
    // because on the Einstein it does not drive `/IRQ` at all.
    fn feed_interrupt_pins(&mut self) {
        self.cpu.irq = self.interrupting_device().is_some();
    }

    fn tick_cpu_and_bus(&mut self) {
        self.cpu.tick();
        let request = self.cpu.bus_request();
        self.handle_bus(request);
    }

    fn tick_chips(&mut self) {
        self.fdc.tick();
        self.ctc.pass(1);
        self.adc.run(1);
        self.parallel.run(1);

        let mut frame_complete = false;
        self.vdp_accum += VDP_CLOCK_HZ;
        while self.vdp_accum >= CPU_CLOCK_HZ {
            self.vdp_accum -= CPU_CLOCK_HZ;
            frame_complete |= self.vdp.tick();
        }
        self.vdp_frame_wrapped = frame_complete;

        self.psg_phase ^= 1;
        if self.psg_phase == 0 {
            self.psg.tick();
        }

        self.cpu_tstates += 1;
    }
}

impl emu198x_zilog_z80::Z80Stepper for Einstein {
    fn z80_instructions_retired(&self) -> u64 {
        self.cpu.instructions_retired()
    }

    fn step_tick(&mut self) {
        self.tick_tstate();
        self.settle();
    }
}

/// Read a CPCEMU standard or extended `.DSK` image, the standard 3" disk
/// container that the Einstein shares with the Amstrad CPC, PCW and Spectrum +3.
///
/// Most Einstein disks are a plain grid: 40 tracks of ten 512-byte sectors with
/// IDs 0 to 9. Those become a flat [`Disk`], with each sector placed by its ID.
/// Any other keeps each track's own sectors, with the IDs, marks and CRC errors
/// recorded on them.
///
/// Fails if the image is damaged, or holds something the controller can't: see
/// [`recorded_sector`].
fn parse_cpc_dsk(dsk: &[u8]) -> Result<Disk, String> {
    let image = format198x_amstrad_cpc_dsk::parse_container(dsk)?;
    let sides = usize::from(image.sides);
    let mut tracks: Vec<Option<ContainerTrack>> = Vec::new();
    tracks.resize_with(usize::from(image.tracks_per_side) * sides, || None);
    for slot in image.tracks {
        let Some(header) = slot.header else {
            continue;
        };
        let place = usize::from(header.track) * sides + usize::from(header.side);
        match tracks.get_mut(place) {
            Some(track @ None) if usize::from(header.side) < sides => *track = Some(slot),
            _ => return Err("DSK has an out-of-range or duplicate track".into()),
        }
    }
    if tracks.iter().flatten().all(|slot| slot.sectors.is_empty()) {
        return Err("DSK has no formatted tracks".into());
    }
    if let Some(disk) = grid_disk(&tracks, sides) {
        return Ok(disk);
    }
    let tracks: Result<Vec<Vec<RecordedSector>>, String> = tracks
        .into_iter()
        .map(|slot| {
            let sectors = slot.map(|slot| slot.sectors).unwrap_or_default();
            sectors.into_iter().map(recorded_sector).collect()
        })
        .collect();
    Ok(Disk::from_recorded_tracks(tracks?, sides))
}

/// The tracks as one flat disk, or `None` if they are not a plain grid of
/// sectors. A track that the image leaves out reads as zeros.
fn grid_disk(tracks: &[Option<ContainerTrack>], sides: usize) -> Option<Disk> {
    let first = tracks.iter().flatten().next()?;
    let count = first.sectors.len();
    let size_code = first.sectors.first()?.n;
    let size = 128_usize.checked_shl(size_code.into())?;
    let first_id = first.sectors.iter().map(|sector| sector.id).min()?;
    let mut flat = vec![0; (tracks.len() * count).checked_mul(size)?];
    for (place, slot) in tracks.iter().enumerate() {
        let Some(slot) = slot else {
            continue;
        };
        let mut seen = vec![false; count];
        if slot.sectors.len() != count {
            return None;
        }
        for sector in &slot.sectors {
            let index = usize::from(sector.id.checked_sub(first_id)?);
            let plain = usize::from(sector.c) == place / sides
                && usize::from(sector.h) == place % sides
                && sector.n == size_code
                && sector.data.len() == size
                && sector.st1 == 0
                && sector.st2 == 0;
            if !plain || std::mem::replace(seen.get_mut(index)?, true) {
                return None;
            }
            let start = (place * count + index) * size;
            flat[start..start + size].copy_from_slice(&sector.data);
        }
    }
    let track_count = tracks.len() / sides;
    Some(Disk::new(flat, track_count, sides, count, size).with_first_sector_id(first_id))
}

/// A sector as the controller will find it.
///
/// The image gives the status a uPD765 had after reading the sector. Data Error
/// (`ST1` bit 5) means a bad CRC, in the data field if `ST2` bit 5 is set too
/// and in the ID field if not. Control Mark (`ST2` bit 6) means a deleted-data
/// mark.
///
/// Fails if there is any other status, such as a missing address mark, or if the
/// data is not as long as the ID says. Some images do that to hold several
/// readings of a sector that never reads the same twice.
fn recorded_sector(sector: DiskSector) -> Result<RecordedSector, String> {
    if sector.st1 & !DATA_ERROR != 0 || sector.st2 & !(DATA_ERROR | CONTROL_MARK) != 0 {
        return Err("DSK recorded sector status is unsupported".into());
    }
    if sector.n > 3 {
        return Err("DSK sector-size code is too large".into());
    }
    let in_data = sector.st2 & DATA_ERROR != 0;
    let in_id = sector.st1 & DATA_ERROR != 0 && !in_data;
    let id = [sector.c, sector.h, sector.id, sector.n];
    let recorded = RecordedSector::new(id, sector.data)
        .ok_or("DSK variable stored sector lengths are unsupported")?;
    Ok(recorded
        .with_deleted_mark(sector.st2 & CONTROL_MARK != 0)
        .with_id_crc_error(in_id)
        .with_data_crc_error(in_data))
}

/// A disk as an extended `.DSK` image: the reverse of [`parse_cpc_dsk`].
///
/// The encoder fills in what a [`Disk`] doesn't hold, such as the gaps and the
/// image's creator.
fn encode_cpc_dsk(disk: &Disk) -> Result<Vec<u8>, String> {
    let sides = disk.sides();
    let tracks = (0..sides)
        .map(|side| {
            (0..disk.tracks())
                .map(|track| {
                    let sectors = match disk.recorded_track(track, side) {
                        Some(sectors) => sectors.iter().map(dsk_sector).collect(),
                        None => grid_sectors(disk, track, side),
                    };
                    Ok(DiskTrack { sectors: sectors? })
                })
                .collect()
        })
        .collect::<Result<_, String>>()?;
    format198x_amstrad_cpc_dsk::encode_extended(&DiskImage {
        sides: u8::try_from(sides).map_err(|_| "too many sides for a DSK")?,
        tracks_per_side: u8::try_from(disk.tracks()).map_err(|_| "too many tracks for a DSK")?,
        tracks,
    })
}

/// A recorded sector with the status a uPD765 would give after reading it: the
/// reverse of [`recorded_sector`].
fn dsk_sector(sector: &RecordedSector) -> Result<DiskSector, String> {
    let [c, h, id, n] = sector.id();
    let (in_id, in_data) = (sector.has_id_crc_error(), sector.has_data_crc_error());
    if in_id && in_data {
        return Err(format!(
            "sector {id} has CRC errors in both its fields, which a DSK can't record"
        ));
    }
    let flag = |is_set: bool, bit: u8| if is_set { bit } else { 0 };
    Ok(DiskSector {
        c,
        h,
        id,
        n,
        st1: flag(in_id || in_data, DATA_ERROR),
        st2: flag(in_data, DATA_ERROR) | flag(sector.is_deleted(), CONTROL_MARK),
        data: sector.data().to_vec(),
    })
}

/// One track of a flat disk, in order of sector ID. IDs run from the disk's
/// first, and the track and side in them are the real ones.
fn grid_sectors(disk: &Disk, track: usize, side: usize) -> Result<Vec<DiskSector>, String> {
    let (count, size) = (disk.sectors_per_track(), disk.sector_size());
    let n = (0..=3)
        .find(|&n| 128 << n == size)
        .ok_or_else(|| format!("a DSK can't hold {size}-byte sectors"))?;
    let start = (track * disk.sides() + side) * count * size;
    let bytes = disk
        .data()
        .get(start..start + count * size)
        .ok_or("the disk is shorter than its tracks")?;
    bytes
        .chunks_exact(size)
        .enumerate()
        .map(|(index, data)| {
            let number = |value: usize| {
                u8::try_from(value).map_err(|_| "a sector ID is over 255".to_owned())
            };
            Ok(DiskSector {
                c: number(track)?,
                h: number(side)?,
                id: number(usize::from(disk.first_sector_id()) + index)?,
                n,
                st1: 0,
                st2: 0,
                data: data.to_vec(),
            })
        })
        .collect()
}

/// One captured I/O port access, for the debug trace.
#[derive(Debug, Clone, Copy)]
pub struct IoEvent {
    /// CPU program counter at the time of the access.
    pub pc: u16,
    /// I/O port (low 8 bits of the address bus).
    pub port: u8,
    /// Byte written, or byte returned on a read.
    pub value: u8,
    /// `true` for `OUT`, `false` for `IN`.
    pub write: bool,
}

impl Einstein {
    /// Write one byte through the bus (RAM accepts it; ROM ignores it).
    pub fn poke(&mut self, addr: u16, value: u8) {
        self.mem_write(addr, value);
    }

    /// Start (or restart) the I/O port-access trace.
    pub fn start_io_trace(&mut self) {
        self.io_trace = Some(Vec::new());
    }

    /// Stop tracing and return the captured I/O events.
    pub fn take_io_trace(&mut self) -> Vec<IoEvent> {
        self.io_trace.take().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Letting the Z80 run ahead must never show. Each random program is raced
    /// against the same machine stepped one T-state at a time.
    #[test]
    fn running_ahead_matches_stepping_every_chip() {
        let (mut frames, mut heard, mut commands) = (0, 0, 0);
        let (mut printed, mut sent, mut received) = (0, 0, 0);
        let mut handled = [0_u32; 5];
        for seed in 1..=12_u64 {
            let mut state = 0x5EED_3713 * seed;
            let mut rng = move |n: u64| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state >> 20) % n
            };
            let rom = random_rom(&mut rng);
            let make = || {
                let mut einstein = Einstein::new(rom.clone());
                // The same program either side of port $24.
                einstein.ram[..rom.len()].copy_from_slice(&rom);
                if seed % 3 != 0 {
                    let data = (0..40 * 10 * 512_u32).map(|n| (n ^ (n >> 8)) as u8);
                    einstein.insert_disk(0, data.collect(), 10, 512, 1);
                }
                einstein.connect_printer(seed % 4 != 0);
                einstein.connect_serial_line(seed % 5 != 0);
                einstein
            };
            let (mut ahead, mut stepped) = (make(), make());
            for turn in 0..900 {
                let limit = [1 + rng(8), 1 + rng(300), 1 + rng(9_000)][rng(3) as usize];
                let target = ahead.cpu_tstates + limit;
                // The keyboard's request, which `run_frame` raises.
                if rng(4) == 0 {
                    (ahead.kbd_int_pending, stepped.kbd_int_pending) = (true, true);
                }
                if rng(8) == 0 {
                    let held = rng(4) == 0;
                    ahead.set_fire_button(1, held);
                    stepped.set_fire_button(1, held);
                }
                if rng(16) == 0 {
                    let bytes = [rng(256) as u8, rng(256) as u8];
                    ahead.queue_serial_input(&bytes);
                    received += usize::from(stepped.queue_serial_input(&bytes)) * bytes.len();
                }
                (ahead.vdp_frame_wrapped, stepped.vdp_frame_wrapped) = (false, false);
                while ahead.cpu_tstates < target && !ahead.vdp_frame_wrapped {
                    ahead.run_ahead(target - ahead.cpu_tstates);
                }
                ahead.settle();
                while stepped.cpu_tstates < target && !stepped.vdp_frame_wrapped {
                    stepped.tick_tstate();
                }
                stepped.settle();
                assert_eq!(
                    (ahead.cpu_tstates, ahead.vdp_frame_wrapped, ahead.cadence_hc),
                    (
                        stepped.cpu_tstates,
                        stepped.vdp_frame_wrapped,
                        stepped.cadence_hc
                    ),
                    "seed {seed}, turn {turn}: where it stopped"
                );
                assert!(
                    postcard::to_allocvec(&ahead).expect("saves")
                        == postcard::to_allocvec(&stepped).expect("saves"),
                    "seed {seed}, turn {turn}: saved state"
                );
                assert!(
                    ahead.framebuffer() == stepped.framebuffer(),
                    "seed {seed}, turn {turn}: picture"
                );
                // Each handler counts itself in RAM.
                for (total, count) in handled.iter_mut().zip(HANDLER_COUNTS) {
                    *total += u32::from(stepped.ram[usize::from(count)]);
                    stepped.ram[usize::from(count)] = 0;
                    ahead.ram[usize::from(count)] = 0;
                }
                commands += u32::from(stepped.fdc.quiet_cycles() != u32::MAX);
                let output = [stepped.take_printed(), stepped.drain_serial_output()];
                printed += output[0].len();
                sent += output[1].len();
                assert_eq!([ahead.take_printed(), ahead.drain_serial_output()], output);
                if stepped.vdp_frame_wrapped || rng(20) == 0 {
                    frames += u32::from(stepped.vdp_frame_wrapped);
                    let sound = stepped.take_audio_buffer();
                    assert_eq!(ahead.take_audio_buffer(), sound);
                    heard += sound.iter().filter(|&&sample| sample != 0.0).count();
                }
            }
            received -= stepped.serial_input_pending();
            let pc = stepped.cpu.regs.pc;
            assert!(pc < 0x2000, "seed {seed} left its program: {pc:04X}");
        }
        assert!(
            frames > 60
                && handled.iter().all(|&count| count > 100)
                && heard > 10_000
                && commands > 40
                && [printed, sent, received].iter().all(|&count| count > 100),
            "too little: {frames} frames, {handled:?} interrupts, {heard} samples, {commands} \
             commands, {printed} printed, {sent} sent, {received} received"
        );
    }

    /// Where [`random_rom`]'s handlers for the keyboard, CTC, ADC, fire button
    /// and PIO count themselves.
    const HANDLER_COUNTS: [u16; 5] = [0xEF00, 0xEF01, 0xEF02, 0xEF03, 0xEF04];

    /// Random use of the VDP, PSG, CTC, ADC, disk controller, serial and
    /// parallel chips and paging port, with delays and HALTs, under interrupts
    /// from every device.
    fn random_rom(rng: &mut impl FnMut(u64) -> u64) -> Vec<u8> {
        fn out(code: &mut Vec<u8>, port: u8, value: u8) {
            code.extend([0x3E, value, 0xD3, port]); // LD A,value : OUT (port),A
        }
        let mut rom = vec![0; 0x2000];
        rom[..3].copy_from_slice(&[0xC3, 0x40, 0x00]); // JP $0040
        // LD SP,$F000 : LD A,$1E : LD I,A : IM 2
        let mut code = vec![0x31, 0x00, 0xF0, 0x3E, 0x1E, 0xED, 0x47, 0xED, 0x5E];
        for value in [0xE0, 0x81] {
            out(&mut code, 0x09, value); // Display and VDP interrupt on
        }
        for port in [0x20, 0x21, 0x25, 0x28] {
            out(&mut code, port, 0); // Interrupts on, and the CTC's vector
        }
        out(&mut code, 0x23, 1); // Drive 0
        for value in [0x4E, 0x27] {
            out(&mut code, 0x11, value); // 16 clocks to a bit, 8 data bits
        }
        for value in [0x0E, 0x0F, 0x87] {
            out(&mut code, 0x31, value); // Port A: a vector, output, interrupt
        }
        code.push(0xFB); // EI
        let start = 0x40 + code.len() as u16;
        while code.len() < 0x1A00 {
            match rng(26) {
                0 | 1 => out(&mut code, 0x08, rng(256) as u8), // VRAM
                2 | 3 => {
                    // A VDP register or address
                    let register = rng(8) as u8;
                    let value = if register == 1 {
                        0x60 | rng(4) as u8
                    } else {
                        rng(256) as u8
                    };
                    let command = [0x80 | register, rng(0x80) as u8][rng(2) as usize];
                    out(&mut code, 0x09, value);
                    out(&mut code, 0x09, command);
                }
                4 | 5 => {
                    out(&mut code, 0x02, rng(16) as u8); // A PSG register
                    out(&mut code, 0x03, rng(256) as u8);
                }
                6 | 7 => {
                    let port = [
                        0x02, 0x08, 0x09, 0x18, 0x1B, 0x20, 0x28, 0x29, 0x2A, 0x2B, 0x38, 0x10,
                        0x11, 0x30, 0x32,
                    ][rng(15) as usize];
                    code.extend([0xDB, port, 0x32, rng(256) as u8, 0xE0]);
                }
                8 | 12 => {
                    // Track, sector and data, then a disk command
                    out(&mut code, 0x1A, rng(10) as u8);
                    out(&mut code, 0x1B, rng(40) as u8);
                    let command = [0x00, 0x10, 0x50, 0x80, 0x88, 0xA0, 0xC0, 0xD0];
                    out(&mut code, 0x18, command[rng(8) as usize] | rng(4) as u8);
                }
                9 => out(&mut code, 0x24, 0), // Page
                10 => {
                    let port = [0x20, 0x21, 0x25][rng(3) as usize];
                    out(&mut code, port, (rng(4) == 0) as u8); // Mask
                }
                13 => out(&mut code, 0x38, rng(16) as u8), // Convert
                14 | 15 => {
                    // A CTC channel: control word, then its constant
                    let channel = 0x28 + rng(4) as u8;
                    let mut control = 0x05 | rng(256) as u8;
                    if control & 0x40 != 0 && channel != 0x2B && rng(8) != 0 {
                        control &= 0x7F; // It would seldom leave the Z80 alone.
                    }
                    out(&mut code, channel, control);
                    out(&mut code, channel, 60 + rng(190) as u8);
                }
                16 => {
                    // Channels 2 and 3 as the MOS sets them, but quicker
                    for (port, value) in [(0x2A, 0x1F), (0x2A, 60), (0x2B, 0xDF), (0x2B, 3)] {
                        out(&mut code, port, value);
                    }
                }
                20 | 21 => out(&mut code, 0x30, rng(256) as u8), // Print
                22 | 23 => out(&mut code, 0x10, rng(256) as u8), // Send
                24 => out(&mut code, 0x11, 0x27 | rng(256) as u8 & 0xB8),
                25 => {
                    // A quick rate for one direction
                    let channel = 0x28 + rng(2) as u8;
                    out(&mut code, channel, 0x47);
                    out(&mut code, channel, 1 + rng(20) as u8);
                }
                11 => code.push(0xFB), // EI
                // LD B,n : DJNZ
                _ => code.extend([0x06, 1 + rng(255) as u8, 0x10, 0xFE]),
            }
        }
        let [lo, hi] = start.to_le_bytes();
        code.extend([0xC3, lo, hi]);
        rom[0x40..0x40 + code.len()].copy_from_slice(&code);
        // PUSH AF : LD A,(count) : INC A : LD (count),A : LD A,1 : the device's
        // own port : POP AF : EI : RETI
        for (index, (count, port)) in HANDLER_COUNTS
            .into_iter()
            .zip([[0xDB, 0x20], [0, 0], [0xDB, 0x38], [0xD3, 0x25], [0, 0]])
            .enumerate()
        {
            let [lo, hi] = count.to_le_bytes();
            let handler = 0x1D00 + 0x20 * index;
            rom[handler..handler + 16].copy_from_slice(&[
                0xF5, 0x3A, lo, hi, 0x3C, 0x32, lo, hi, 0x3E, 1, port[0], port[1], 0xF1, 0xFB,
                0xED, 0x4D,
            ]);
        }
        for (vector, handler) in [0x20, 0x20, 0x20, 0x20, 0x00, 0x40, 0x60, 0x80]
            .into_iter()
            .enumerate()
        {
            rom[0x1E00 + 2 * vector..0x1E02 + 2 * vector].copy_from_slice(&[handler, 0x1D]);
        }
        rom
    }

    fn trap_rom() -> Vec<u8> {
        let mut rom = vec![0u8; 0x2000];
        rom[0x0008] = 0x18;
        rom[0x0009] = 0xFE;
        rom
    }

    /// Long enough for any disk command: three seconds.
    const DISK_WAIT: u32 = 3 * CPU_CLOCK_HZ as u32;

    #[test]
    fn pal_frame_runs_one_vdp_frame_of_4mhz_tstates() {
        let mut sys = Einstein::new(trap_rom());
        let first = sys.run_frame();
        let second = sys.run_frame();
        // One full PAL VDP frame is 342 × 313 dots; at 4 MHz : 5.369318 MHz
        // that is ≈79 746 T-states (4 MHz / 50.16 Hz).
        let expected = 342u64 * 313 * 4_000_000 / 5_369_318;
        for ticks in [first, second] {
            assert!(
                ticks.abs_diff(expected) <= 1,
                "got {ticks} T-states, expected {expected} or {} for one 4 MHz PAL frame",
                expected + 1
            );
        }
    }

    #[test]
    fn many_frames_complete_without_panic() {
        let mut sys = Einstein::new(trap_rom());
        for _ in 0..60 {
            sys.run_frame();
        }
        assert_eq!(sys.frame_count(), 60);
    }

    #[test]
    fn rom_visible_at_reset_toggles_on_port_24() {
        let mut sys = Einstein::new(trap_rom());
        assert!(sys.rom_paged_in());
        assert_eq!(sys.mem_read(0x0008), 0x18);
        // $24 toggles the bank: write pages RAM in, $0008 then reads RAM.
        sys.io_write(0x24, 0x00);
        assert!(!sys.rom_paged_in());
        assert_eq!(sys.mem_read(0x0008), 0x00);
        // Toggling again brings the ROM back.
        sys.io_write(0x24, 0x00);
        assert!(sys.rom_paged_in());
        assert_eq!(sys.mem_read(0x0008), 0x18);
    }

    #[test]
    fn reading_port_24_also_toggles_the_rom() {
        let mut sys = Einstein::new(trap_rom());
        assert!(sys.rom_paged_in());
        let _ = sys.io_read(0x24);
        assert!(!sys.rom_paged_in());
    }

    #[test]
    fn writes_always_land_in_ram_even_with_rom_paged_in() {
        let mut sys = Einstein::new(trap_rom());
        // ROM still in view but write to RAM underneath.
        sys.mem_write(0x0100, 0x42);
        // Toggle the ROM out and re-read.
        sys.io_write(0x24, 0x00);
        assert_eq!(sys.mem_read(0x0100), 0x42);
    }

    #[test]
    fn keyboard_row_selected_via_ay_port_a() {
        let mut sys = Einstein::new(trap_rom());
        sys.keyboard[5] = 0xAB;
        // The MOS drives the row-select lines on AY port A (R14) and reads
        // the columns back on port B (R15). Select R14, drive row 5 low
        // (active low), then read R15 — it returns that row's columns.
        sys.io_write(0x02, 14); // select R14 (port A)
        sys.io_write(0x03, !(1 << 5)); // 0xDF: row 5 selected
        sys.io_write(0x02, 15); // select R15 (port B)
        assert_eq!(sys.io_read(0x02), 0xAB);
    }

    #[test]
    fn vdp_dot_ratio_is_exact_5_369_to_4_mhz() {
        // The VDP advances 5_369_318 dots per 4_000_000 T-states — the true
        // 4 MHz Einstein ratio (≈1.342 dots/T-state), not the 3:2 (=1.5) the
        // 3.58 MHz TMS9918 machines use. The accumulator yields exactly
        // VDP_CLOCK_HZ dots over CPU_CLOCK_HZ T-states with no drift, the
        // same recurrence `tick_tstate` runs.
        let mut accum = 0i64;
        let mut dots = 0i64;
        for _ in 0..CPU_CLOCK_HZ {
            accum += VDP_CLOCK_HZ;
            while accum >= CPU_CLOCK_HZ {
                accum -= CPU_CLOCK_HZ;
                dots += 1;
            }
        }
        assert_eq!(dots, VDP_CLOCK_HZ);
        assert_eq!(accum, 0);
    }

    #[test]
    fn keyboard_contacts_remain_visible_with_ay_port_b_in_output_mode() {
        let mut sys = Einstein::new(trap_rom());
        sys.io_write(0x02, 7);
        sys.io_write(0x03, 0xC0); // Both I/O ports output.
        sys.io_write(0x02, 14);
        sys.io_write(0x03, !(1 << 5)); // Select keyboard row 5.
        sys.io_write(0x02, 15);
        sys.io_write(0x03, 0xFF);
        sys.keyboard[5] = 0xAB;
        assert_eq!(sys.io_read(0x02), 0xAB, "pressed keys ground columns");
        sys.io_write(0x03, 0xF0);
        assert_eq!(sys.io_read(0x02), 0xA0, "latch and contacts both drive");
        sys.keyboard[5] = 0xFF;
        assert_eq!(
            sys.io_read(0x02),
            0xF0,
            "release preserves the output latch"
        );
    }

    #[test]
    fn software_reset_ports_reset_both_psg_and_fdc() {
        for port in [0x00, 0x01, 0x04, 0x05, 0xab00, 0xff05] {
            for read in [false, true] {
                let mut sys = Einstein::new(trap_rom());
                sys.io_write(0x02, 8);
                sys.io_write(0x03, 0x0f);
                sys.io_write(0x1a, 7);
                assert_eq!((sys.io_read(0x02), sys.io_read(0x1a)), (15, 7));

                if read {
                    assert_eq!(sys.io_read(port), 0xff);
                } else {
                    sys.io_write(port, 0xa5);
                }

                sys.io_write(0x02, 8);
                assert_eq!(
                    (sys.io_read(0x02), sys.io_read(0x1a)),
                    (0, 1),
                    "software reset at port {port:#06x}, read={read}"
                );
            }
        }
    }

    #[test]
    fn ay_watch_captures_psg_data_writes() {
        let mut sys = Einstein::new(trap_rom());
        assert!(sys.ay_write_watch_records().is_none());
        let cap = sys.start_ay_write_watch();
        assert!(cap > 0);
        sys.io_write(0x02, 7); // select R7
        sys.io_write(0x03, 0x38); // data
        sys.io_write(0x02, 8); // select R8
        sys.io_write(0x03, 0x0F); // data
        let records = sys.ay_write_watch_records().expect("armed");
        assert_eq!(records.len(), 2);
        assert_eq!((records[0].register, records[0].value), (7, 0x38));
        assert_eq!((records[1].register, records[1].value), (8, 0x0F));
        sys.clear_ay_write_watch_records();
        assert_eq!(sys.ay_write_watch_records().expect("armed").len(), 0);
        sys.stop_ay_write_watch();
        assert!(sys.ay_write_watch_records().is_none());
    }

    #[test]
    fn key_press_and_release() {
        let mut sys = Einstein::new(trap_rom());
        sys.press_key(2, 5);
        assert_eq!(sys.keyboard[2] & (1 << 5), 0);
        sys.release_key(2, 5);
        assert_eq!(sys.keyboard[2] & (1 << 5), 1 << 5);
    }

    #[test]
    fn analogue_joystick_reads_through_the_adc0844() {
        let mut sys = Einstein::new(trap_rom());
        sys.set_adc_channel(0, 0xC0); // joy1 X
        sys.set_adc_channel(1, 0x30); // joy1 Y

        // Single-ended channel 1 ($04) reads joy1 X back directly.
        sys.io_write(0x38, 0x04);
        assert_eq!(sys.io_read(0x38), 0, "still converting");
        sys.adc.run(40 * 4);
        assert_eq!(sys.io_read(0x38), 0xC0, "channel 1 = joy1 X");
        // Channel 2 ($05) reads joy1 Y.
        sys.io_write(0x38, 0x05);
        sys.adc.run(40 * 4);
        assert_eq!(sys.io_read(0x38), 0x30, "channel 2 = joy1 Y");
        // Idle joy2 X (channel 3) reads centre.
        sys.io_write(0x38, 0x06);
        sys.adc.run(40 * 4);
        assert_eq!(sys.io_read(0x38), 0x80, "channel 3 idle = centre");
    }

    #[test]
    fn joystick_fire_buttons_read_on_port_20_active_low() {
        let mut sys = Einstein::new(trap_rom());
        // Idle: bits 0-1 high (no fire).
        assert_eq!(sys.io_read(0x20) & 0x03, 0x03);
        sys.set_fire_button(1, true);
        assert_eq!(sys.io_read(0x20) & 0x01, 0, "joy1 fire → bit 0 low");
        assert_eq!(sys.io_read(0x20) & 0x02, 0x02, "joy2 idle → bit 1 high");
        sys.set_fire_button(2, true);
        assert_eq!(sys.io_read(0x20) & 0x03, 0, "both fire → bits 0-1 low");
    }

    #[test]
    fn fdc_reads_a_sector_from_an_inserted_disk() {
        // The WD1770 command engine is unit-tested in `emu198x-western-digital-wd1770`;
        // here we only check the machine-level wiring: a disk inserted through
        // the public API reads back through ports $18-$1B after a $23 select.
        let bios = vec![0u8; 0x2000];
        let mut sys = Einstein::new(bios);
        let mut data = vec![0u8; 10 * 512];
        data[0] = 0xAA; // track 0, sector 1, first byte
        data[511] = 0xBB; // last byte of that sector
        sys.insert_disk(0, data, 10, 512, 1);

        sys.io_write(0x23, 0x01); // drive 0, side 0
        sys.io_write(0x18, 0x00); // restore
        sys.fdc.run(DISK_WAIT);
        sys.io_write(0x1A, 1); // sector register = 1
        sys.io_write(0x18, 0x80); // read sector
        sys.fdc.run(DISK_WAIT);
        assert_ne!(sys.io_read(0x18) & 0x02, 0, "DRQ should be raised");
        assert_eq!(sys.io_read(0x1B), 0xAA, "first sector byte");
        let mut last = 0;
        for _ in 1..512 {
            last = sys.io_read(0x1B);
        }
        assert_eq!(last, 0xBB, "last sector byte");
        assert_eq!(
            sys.io_read(0x18) & 0x01,
            0,
            "BUSY clears after the transfer"
        );
    }

    /// Write Sector through the ports, on a drive, track 0 side 0.
    fn write_sector(sys: &mut Einstein, drive: u8, sector: u8, command: u8, value: u8) {
        sys.io_write(0x23, 1 << drive);
        sys.io_write(0x18, 0x00); // Restore
        sys.fdc.run(DISK_WAIT);
        sys.io_write(0x1A, sector);
        sys.io_write(0x18, command);
        sys.fdc.run(DISK_WAIT);
        for _ in 0..512 {
            sys.io_write(0x1B, value);
        }
        sys.fdc.run(DISK_WAIT);
    }

    fn sectors(dsk: &[u8]) -> Vec<(u8, u8, Vec<u8>)> {
        let image = format198x_amstrad_cpc_dsk::parse(dsk).expect("a DSK");
        let tracks = image.tracks.into_iter().flatten();
        let sectors = tracks.flat_map(|track| track.sectors);
        sectors.map(|s| (s.id, s.st2, s.data)).collect()
    }

    #[test]
    fn each_drive_exports_what_was_written_to_it() {
        let blank = Einstein::blank_cpc_dsk().expect("encodes");
        for drive in 0..DRIVES {
            let mut sys = Einstein::new(trap_rom());
            for other in 0..DRIVES {
                sys.insert_cpc_dsk(other, &blank).expect("a disk");
            }
            write_sector(&mut sys, drive as u8, 3, 0xA0, 0x5A);
            for other in 0..DRIVES {
                let export = sys.export_cpc_dsk(other).expect("exports");
                if other != drive {
                    assert!(export == blank, "drive {other} after drive {drive}");
                    continue;
                }
                let mut expected = sectors(&blank);
                expected[3].2.fill(0x5A);
                assert!(sectors(&export) == expected, "drive {drive}");
            }
        }
    }

    /// A disk whose bytes are all their track number, plus 100 on drive 1.
    fn track_numbers(drive: u8) -> Vec<u8> {
        let track = |track| vec![track + 100 * drive; 10 * 512];
        (0..40).flat_map(track).collect()
    }

    /// Each drive's head stays where it is while another drive's moves. The MOS
    /// depends on it (see [`DriveHeads`]).
    #[test]
    fn each_drive_keeps_its_own_head_position() {
        let mut sys = Einstein::new(trap_rom());
        for drive in 0..2 {
            sys.insert_disk(drive.into(), track_numbers(drive), 10, 512, 1);
        }
        let seek = |sys: &mut Einstein, track| {
            sys.io_write(0x1B, track);
            sys.io_write(0x18, 0x10);
            sys.fdc.run(DISK_WAIT);
        };
        let track_under_head = |sys: &mut Einstein| {
            sys.io_write(0x1A, 1);
            sys.io_write(0x18, 0x80);
            sys.fdc.run(DISK_WAIT);
            let byte = sys.io_read(0x1B);
            sys.io_write(0x18, 0xD0);
            byte
        };
        sys.io_write(0x23, 0x01);
        seek(&mut sys, 20);
        sys.io_write(0x23, 0x02);
        seek(&mut sys, 5);
        sys.io_write(0x23, 0x01);
        assert_eq!(track_under_head(&mut sys), 20);
        // A saved state has both heads.
        let save = postcard::to_allocvec(&sys).expect("saves");
        let mut sys: Einstein = postcard::from_bytes(&save).expect("loads");
        sys.finish_restore();
        sys.io_write(0x23, 0x02);
        assert_eq!(track_under_head(&mut sys), 105);

        // With no drive selected, a Restore moves no head.
        sys.io_write(0x23, 0x00);
        sys.io_write(0x18, 0x00);
        sys.fdc.run(DISK_WAIT);
        for (select, track) in [(0x02, 105), (0x01, 20)] {
            sys.io_write(0x23, select);
            assert_eq!(track_under_head(&mut sys), track);
        }
    }

    #[test]
    fn a_protected_disk_is_exported_as_it_went_in() {
        let blank = Einstein::blank_cpc_dsk().expect("encodes");
        let mut sys = Einstein::new(trap_rom());
        sys.insert_cpc_dsk(0, &blank).expect("a disk");
        sys.set_write_protected(0, true);
        write_sector(&mut sys, 0, 3, 0xA0, 0x5A);
        assert_ne!(sys.io_read(0x18) & 0x40, 0, "Write Protect");
        assert!(sys.export_cpc_dsk(0).expect("exports") == blank);
    }

    /// A deleted-data mark written by the machine, on a disk that keeps them.
    #[test]
    fn a_deleted_sector_the_machine_wrote_is_exported_as_one() {
        let mut dsk = Einstein::blank_cpc_dsk().expect("encodes");
        dsk[0x118 + 8 * 9 + 2] = 200; // Sector 9's ID
        let mut sys = Einstein::new(trap_rom());
        sys.insert_cpc_dsk(0, &dsk).expect("a disk");
        write_sector(&mut sys, 0, 200, 0xA1, 0x5A);
        let export = sectors(&sys.export_cpc_dsk(0).expect("exports"));
        assert!(export[9] == (200, CONTROL_MARK, vec![0x5A; 512]));
        assert!(export[..9] == sectors(&dsk)[..9]);
    }

    /// Write Track, with one sector of 128 bytes. A DSK that isn't a plain grid
    /// keeps any layout.
    #[test]
    fn a_track_formatted_another_way_is_exported() {
        let mut dsk = Einstein::blank_cpc_dsk().expect("encodes");
        dsk[0x118 + 8 * 9 + 2] = 200;
        let mut sys = Einstein::new(trap_rom());
        sys.insert_cpc_dsk(0, &dsk).expect("a disk");
        sys.io_write(0x23, 1);
        sys.io_write(0x18, 0x00);
        sys.fdc.run(DISK_WAIT);
        sys.io_write(0x18, 0xF0);
        while !sys.fdc.drq() {
            sys.fdc.tick();
        }
        let mut track = vec![0x4E; 60];
        track.extend([0, 0, 0, 0xF5, 0xF5, 0xF5, 0xFE, 7, 1, 66, 0, 0xF7]);
        track.extend([0x4E; 22]);
        track.extend([0, 0, 0, 0xF5, 0xF5, 0xF5, 0xFB]);
        track.extend([0x33; 128]);
        track.push(0xF7);
        track.resize(7000, 0x4E);
        for byte in track {
            sys.io_write(0x1B, byte);
        }
        sys.fdc.run(DISK_WAIT);

        let export = sys.export_cpc_dsk(0).expect("exports");
        let image = format198x_amstrad_cpc_dsk::parse(&export).expect("a DSK");
        let [sector] = image.tracks[0][0].sectors.as_slice() else {
            panic!("{:?}", image.tracks[0][0].sectors.len());
        };
        let id = [sector.c, sector.h, sector.id, sector.n];
        assert_eq!(id, [7, 1, 66, 0]);
        assert_eq!(sector.data, [0x33; 128]);
        assert_eq!(image.tracks[0][1].sectors.len(), 10, "the next track");
    }

    #[test]
    fn what_a_dsk_cannot_hold_is_an_error() {
        let sector = || RecordedSector::new([0, 0, 1, 0], vec![0; 128]).expect("a sector");
        let both = sector().with_id_crc_error(true).with_data_crc_error(true);
        for (track, reason) in [
            (vec![both], "both its fields"),
            (vec![sector(); 30], "sector information"),
        ] {
            let error = encode_cpc_dsk(&Disk::from_recorded_tracks(vec![track], 1))
                .expect_err("can't be held");
            assert!(error.contains(reason), "{error}");
        }
        assert!(Einstein::new(trap_rom()).export_cpc_dsk(0).is_err());
    }

    /// Between frames the CTC may be owed clocks, which a save has to include.
    #[test]
    fn a_save_between_frames_keeps_the_ctc_in_time() {
        let mut machine = Einstein::new(vec![0x00; 0x2000]);
        for (port, value) in [(0x2A, 0x25), (0x2A, 200), (0x2B, 0xD5), (0x2B, 250)] {
            machine.io_write(port, value);
        }
        machine.run_frame();
        let save = postcard::to_allocvec(&machine).expect("saves");
        let mut loaded: Einstein = postcard::from_bytes(&save).expect("loads");
        for _ in 0..3 {
            machine.run_frame();
            loaded.run_frame();
        }
        assert_eq!(
            postcard::to_allocvec(&loaded).expect("saves"),
            postcard::to_allocvec(&machine).expect("saves")
        );
    }

    #[test]
    fn snapshot_round_trips_live_state() {
        let mut sys = Einstein::new(trap_rom());
        // Give the FDC live state too: an inserted disk that a write dirties,
        // so the snapshot has to carry the controller and its (modified) image.
        sys.insert_disk(0, vec![0u8; 10 * 512], 10, 512, 1);
        sys.run_frame();
        // ⚠ Must be at or above $8000. `peek` observes the Z80 BUS, not the RAM
        // array, and the ROM window covers the lower 32K while paged in (service
        // manual §3.2.2 — A15 gating). This test previously poked $4000, which
        // read back as RAM only because the ROM window was modelled as 8K; on
        // hardware that address returns ROM at reset. A15-high is always DRAM,
        // so $8000 tests what this test means to test.
        sys.poke(0x8000, 0xA5); // a work-RAM byte to carry across the snapshot
        sys.run_frame();
        let s1 = postcard::to_allocvec(&sys).expect("encode snapshot");

        sys.run_frame(); // advance past the snapshot point
        let s2 = postcard::to_allocvec(&sys).expect("encode again");
        assert_ne!(s1, s2, "running a frame should change the serialised state");

        let restored: Einstein = postcard::from_bytes(&s1).expect("decode snapshot");
        let s3 = postcard::to_allocvec(&restored).expect("re-encode restored");
        assert_eq!(
            s1, s3,
            "restore should reproduce the snapshot state exactly"
        );
        assert_eq!(
            restored.peek(0x8000),
            0xA5,
            "poked RAM byte survives restore"
        );
    }

    #[test]
    fn fdc_read_with_no_disk_reports_record_not_found() {
        let bios = vec![0u8; 0x2000];
        let mut sys = Einstein::new(bios);
        sys.io_write(0x1A, 1);
        sys.io_write(0x18, 0x80); // read sector, no disk inserted
        sys.fdc.run(DISK_WAIT);
        let status = sys.io_read(0x18);
        assert_ne!(status & 0x10, 0, "record-not-found should be set");
        assert_eq!(status & 0x01, 0, "command should have finished");
    }

    /// Build a minimal extended CPC `.DSK`: `tracks` tracks, 1 side, `nsec`
    /// sectors of 512 bytes with IDs `0..nsec`, where sector (t, id) is filled
    /// with the byte `t ^ (id << 4) ^ 0x5A` so each sector is identifiable.
    fn synthetic_dsk(tracks: u8, nsec: u8) -> Vec<u8> {
        const SS: usize = 512;
        let track_len = 256 + nsec as usize * SS;
        let mut dsk = vec![0u8; 256 + tracks as usize * track_len];
        dsk[..23].copy_from_slice(b"EXTENDED CPC DSK File\r\n");
        dsk[0x30] = tracks;
        dsk[0x31] = 1;
        for t in 0..tracks as usize {
            dsk[0x34 + t] = (track_len / 256) as u8;
        }
        let mut off = 0x100;
        for t in 0..tracks {
            dsk[off..off + 12].copy_from_slice(b"Track-Info\r\n");
            dsk[off + 0x10] = t;
            dsk[off + 0x11] = 0;
            dsk[off + 0x14] = 2; // N=2 → 512
            dsk[off + 0x15] = nsec;
            for s in 0..nsec {
                let e = off + 0x18 + s as usize * 8;
                dsk[e] = t; // C
                dsk[e + 1] = 0; // H
                dsk[e + 2] = s; // R (sector ID)
                dsk[e + 3] = 2; // N
                dsk[e + 6] = (SS & 0xFF) as u8;
                dsk[e + 7] = (SS >> 8) as u8;
                let data = off + 256 + s as usize * SS;
                dsk[data..data + SS].fill(t ^ (s << 4) ^ 0x5A);
            }
            off += track_len;
        }
        dsk
    }

    #[test]
    fn cpc_dsk_round_trips_through_the_fdc() {
        let mut sys = Einstein::new(vec![0u8; 0x2000]);
        sys.insert_cpc_dsk(0, &synthetic_dsk(5, 10))
            .expect("synthetic DSK parses");

        // Read track 3, sector 7 through the ports and check the marker byte.
        sys.io_write(0x23, 0x01); // drive 0, side 0
        sys.io_write(0x1B, 3); // data register = target track
        sys.io_write(0x18, 0x10); // seek
        sys.fdc.run(DISK_WAIT);
        assert_eq!(sys.io_read(0x19), 3, "seeked to track 3");
        sys.io_write(0x1A, 7); // sector register = ID 7
        sys.io_write(0x18, 0x80); // read sector
        sys.fdc.run(DISK_WAIT);
        let expected = 3u8 ^ (7 << 4) ^ 0x5A;
        for i in 0..512 {
            assert_eq!(sys.io_read(0x1B), expected, "byte {i} of track 3 sector 7");
        }
    }

    #[test]
    fn cpc_dsk_rejects_non_dsk() {
        let mut sys = Einstein::new(vec![0u8; 0x2000]);
        assert!(sys.insert_cpc_dsk(0, b"not a disk image at all").is_err());
    }

    /// The MOS reads the status after a seek and wants bits 7 and 5 set, the
    /// motor on and up to speed, with bits 4, 3 and 0 clear. Anything else is
    /// "Disc: Bad Data!".
    #[test]
    fn a_seek_leaves_the_status_the_mos_waits_for() {
        let mut fresh = Einstein::new(vec![0; 8192]);
        let mut restored: Einstein =
            postcard::from_bytes(&postcard::to_allocvec(&fresh).expect("encode")).expect("decode");
        restored.finish_restore();
        for machine in [&mut fresh, &mut restored] {
            machine.io_write(0x1B, 1);
            machine.io_write(0x18, 0x11);
            assert_eq!(machine.io_read(0x18) & 1, 1, "busy while the head moves");
            machine.fdc.run(DISK_WAIT);
            assert_eq!(machine.io_read(0x18) & 0xB9, 0xA0);
        }
    }

    /// Run until the T-state counter has moved on by at least `tstates`.
    fn pass(sys: &mut Einstein, tstates: u64) {
        let target = sys.cpu_tstates + tstates;
        while sys.cpu_tstates < target {
            sys.run_ahead(target - sys.cpu_tstates);
        }
        sys.settle();
    }

    /// What the MOS does to the serial chip and its clocks at power-on: 9600
    /// baud, 8 data bits, two stop bits.
    fn set_up_serial(sys: &mut Einstein) {
        for (port, value) in [
            (0x28, 0x47),
            (0x28, 13),
            (0x29, 0x47),
            (0x29, 13),
            (0x11, 0xCE),
            (0x11, 0x27),
        ] {
            sys.io_write(port, value);
        }
    }

    /// T-states in one bit at 2 MHz / 13 / 16, which Tatung calls 9600 baud.
    const BIT: u64 = 2 * 13 * 16;

    #[test]
    fn a_serial_character_takes_its_eleven_bits_at_the_ctc_rate() {
        let mut sys = Einstein::new(trap_rom());
        sys.connect_serial_line(true);
        set_up_serial(&mut sys);
        assert_eq!(sys.io_read(0x11), 0x05, "ready and empty");
        sys.io_write(0x10, b'E');
        sys.io_write(0x17, 0x27); // The same chip again at $17.
        pass(&mut sys, 11 * BIT - 30);
        assert!(sys.drain_serial_output().is_empty());
        pass(&mut sys, 60);
        assert_eq!(sys.drain_serial_output(), b"E");
    }

    #[test]
    fn with_nothing_plugged_in_the_serial_chip_holds_its_character() {
        let mut sys = Einstein::new(trap_rom());
        set_up_serial(&mut sys);
        assert!(!sys.queue_serial_input(b"lost"));
        sys.io_write(0x10, b'E');
        pass(&mut sys, 20 * BIT);
        assert_eq!(sys.io_read(0x11) & 1, 0, "not ready for another");
        sys.connect_serial_line(true);
        pass(&mut sys, 12 * BIT);
        assert_eq!(sys.drain_serial_output(), b"E");
        assert_eq!(sys.io_read(0x11), 0x05);
    }

    #[test]
    fn the_far_end_sends_while_rts_is_asserted() {
        let mut sys = Einstein::new(trap_rom());
        sys.connect_serial_line(true);
        set_up_serial(&mut sys);
        sys.io_write(0x11, 0x07); // RTS off
        pass(&mut sys, BIT);
        assert!(sys.queue_serial_input(b"AB"));
        pass(&mut sys, 30 * BIT);
        assert_eq!((sys.serial_input_pending(), sys.io_read(0x11) & 2), (2, 0));
        sys.io_write(0x11, 0x27);
        for byte in *b"AB" {
            pass(&mut sys, 11 * BIT);
            assert_eq!(sys.io_read(0x11) & 0x3A, 2);
            assert_eq!(sys.io_read(0x10), byte);
        }
        assert_eq!(sys.serial_input_pending(), 0);
    }

    #[test]
    fn a_printer_takes_a_byte_and_its_acknowledge_interrupts() {
        let mut sys = Einstein::new(trap_rom());
        for value in [0x10, 0x0F, 0x87] {
            sys.io_write(0x31, value);
        }
        assert_eq!(sys.io_read(0x20) & 0x1C, 0x1C, "no printer");
        sys.io_write(0x30, b'?');
        pass(&mut sys, 2_000);
        assert_eq!(sys.interrupting_device(), None, "and no acknowledge");

        sys.connect_printer(true);
        assert_eq!(sys.io_read(0x20) & 0x1C, 0x10, "on line");
        sys.io_write(0x30, b'E');
        sys.io_write(0x34, b'!'); // Missed: the printer is busy.
        assert_eq!(sys.io_read(0x20) & 0x1C, 0x14);
        pass(&mut sys, 790);
        assert_eq!(sys.interrupting_device(), None);
        pass(&mut sys, 20);
        assert_eq!(sys.io_read(0x20) & 0x1C, 0x10);
        assert_eq!(sys.interrupting_device(), Some(Device::Pio));
        assert_eq!(sys.take_printed(), b"E");

        sys.set_printer_offline(true);
        assert_eq!(sys.io_read(0x20) & 0x1C, 0x14);
        sys.io_write(0x30, b'?');
        assert!(sys.take_printed().is_empty());
    }

    /// The order on the board: keyboard, CTC, ADC, PIO, fire button.
    #[test]
    fn the_pio_sits_between_the_adc_and_the_fire_button() {
        let mut sys = Einstein::new(trap_rom());
        for value in [0x10, 0x0F, 0x87] {
            sys.io_write(0x31, value);
        }
        sys.io_write(0x25, 0);
        sys.set_fire_button(0, true);
        assert_eq!(sys.interrupting_device(), Some(Device::FireButton));
        sys.parallel.pio_mut().strobe_port_a();
        assert_eq!(sys.interrupting_device(), Some(Device::Pio));
        assert_eq!(sys.parallel.pio_mut().acknowledge(), 0x10);
        assert_eq!(sys.interrupting_device(), None, "its handler is running");
        sys.parallel.pio_mut().reti();
        assert_eq!(sys.interrupting_device(), Some(Device::FireButton));
    }
}
