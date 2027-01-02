//! Reading a machine saved before each drive had its own head position.

use serde::Deserialize;

use super::{
    Adc0844, Ay3_8910, CounterTimer, DriveHeads, Einstein, NUM_KEY_ROWS, ParallelPorts, SerialPort,
    Tms9918, Wd1770, Z80,
};

/// An [`Einstein`] as crate versions up to 0.49.5 saved it. Deserialise one,
/// then convert it.
///
/// In those versions one head position served all four drives, so each drive
/// starts where that head was.
#[derive(Deserialize)]
pub struct EinsteinBeforeHeads {
    cpu: Z80,
    vdp: Tms9918,
    psg: Ay3_8910,
    rom: Vec<u8>,
    #[serde(with = "super::boxed_ram")]
    ram: Box<[u8; 65536]>,
    rom_paged_in: bool,
    keyboard: [u8; NUM_KEY_ROWS],
    extra_keys: u8,
    kbd_int_enabled: bool,
    kbd_int_pending: bool,
    adc_int_enabled: bool,
    fire_int_enabled: bool,
    ctc: CounterTimer,
    prev_opcode_ed: bool,
    fdc: Wd1770,
    adc: Adc0844,
    fire: [bool; 2],
    cpu_tstates: u64,
    vdp_accum: i64,
    psg_phase: u8,
    frame_count: u64,
}

impl From<EinsteinBeforeHeads> for Einstein {
    fn from(old: EinsteinBeforeHeads) -> Self {
        Self {
            heads: DriveHeads::shared(&old.fdc),
            serial: SerialPort::as_the_mos_sets_it(),
            parallel: ParallelPorts::as_the_mos_sets_them(),
            cpu: old.cpu,
            vdp: old.vdp,
            psg: old.psg,
            rom: old.rom,
            ram: old.ram,
            rom_paged_in: old.rom_paged_in,
            keyboard: old.keyboard,
            extra_keys: old.extra_keys,
            kbd_int_enabled: old.kbd_int_enabled,
            kbd_int_pending: old.kbd_int_pending,
            adc_int_enabled: old.adc_int_enabled,
            fire_int_enabled: old.fire_int_enabled,
            ctc: old.ctc,
            prev_opcode_ed: old.prev_opcode_ed,
            fdc: old.fdc,
            adc: old.adc,
            fire: old.fire,
            cpu_tstates: old.cpu_tstates,
            vdp_accum: old.vdp_accum,
            psg_phase: old.psg_phase,
            frame_count: old.frame_count,
            cadence_hc: 0,
            vdp_frame_wrapped: false,
            io_trace: None,
            ay_watch: None,
        }
    }
}
