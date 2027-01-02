//! Reading a machine saved before it had a CTC.

use serde::Deserialize;

use super::{
    Adc0844, Ay3_8910, CounterTimer, DriveHeads, Einstein, NUM_KEY_ROWS, ParallelPorts, SerialPort,
    Tms9918, Wd1770, Z80,
};

/// An [`Einstein`] as crate versions up to 0.49.2 saved it. Deserialise one,
/// then convert it.
///
/// Those versions kept the last byte written to port `$28` and nothing else of
/// the CTC. That byte could be a vector, a control word or a time constant, and
/// the other channels' settings were never kept, so the chip starts from reset:
/// its channels stay silent, as they were in the version that made the save,
/// until software sets them again. The ADC and fire-button interrupts start
/// masked, which is also how `/RESET` leaves them, and the ADC has finished
/// converting.
#[derive(Deserialize)]
pub struct EinsteinBeforeCtc {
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
    _ctc_reg: u8,
    fdc: Wd1770,
    adc: AdcBeforeTiming,
    fire: [bool; 2],
    cpu_tstates: u64,
    vdp_accum: i64,
    psg_phase: u8,
    frame_count: u64,
}

#[derive(Deserialize)]
struct AdcBeforeTiming {
    channels: [u8; 4],
    channel: u8,
}

impl From<EinsteinBeforeCtc> for Einstein {
    fn from(old: EinsteinBeforeCtc) -> Self {
        let mut adc = Adc0844 {
            channels: old.adc.channels,
            channel: old.adc.channel,
            ..Adc0844::new()
        };
        adc.result = adc.convert();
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
            adc_int_enabled: false,
            fire_int_enabled: false,
            ctc: CounterTimer::new(),
            prev_opcode_ed: false,
            fdc: old.fdc,
            adc,
            fire: old.fire,
            cpu_tstates: old.cpu_tstates,
            cadence_hc: 0,
            vdp_frame_wrapped: false,
            vdp_accum: old.vdp_accum,
            psg_phase: old.psg_phase,
            frame_count: old.frame_count,
            io_trace: None,
            ay_watch: None,
        }
    }
}
