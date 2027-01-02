//! What goes to the printer and RS-232 sockets reaches the host's outputs.

mod common;

use std::io::{self, Write};

use common::Kept;
use emu198x_runtime_tatung_einstein::{EinsteinRuntime, Model, PortOutput};
use emu198x_shell::{HostIo, MachineCore, NullAudioSink, NullFrameSink, NullTraceSink, ResetKind};

/// Sets up the ports as the MOS does, prints `P` and sends `S`. Then it keeps
/// the 8251's status at `$9000`, and sends what the test puts at `$9001`. Port
/// A's interrupt stays off.
///
/// ```text
///       ; Each value to its port: $47 and 13 to $28, $CE and $27 to $11, $0F to
///       ; $31, 'P' to $30 and 'S' to $10
/// loop: IN A,($11) : LD ($9000),A
///       LD A,($9001) : OR A : JR Z,loop
///       OUT ($10),A : XOR A : LD ($9001),A
///       JR loop
/// ```
fn runtime() -> EinsteinRuntime {
    let mut rom = Vec::new();
    for (port, value) in [
        (0x28, 0x47),
        (0x28, 13),
        (0x11, 0xCE),
        (0x11, 0x27),
        (0x31, 0x0F),
        (0x30, b'P'),
        (0x10, b'S'),
    ] {
        rom.extend([0x3E, value, 0xD3, port]); // LD A,value : OUT (port),A
    }
    rom.extend([0xDB, 0x11, 0x32, 0x00, 0x90]);
    rom.extend([0x3A, 0x01, 0x90, 0xB7, 0x28, 0xF5]);
    rom.extend([0xD3, 0x10, 0xAF, 0x32, 0x01, 0x90, 0x18, 0xED]);
    rom.resize(8 * 1024, 0);
    EinsteinRuntime::new(Model::Einstein, rom).expect("constructs")
}

fn run_frame(runtime: &mut EinsteinRuntime) {
    let mut host = HostIo {
        input_events: &[],
        frame_sink: &mut NullFrameSink,
        audio_sink: &mut NullAudioSink,
        trace_sink: &mut NullTraceSink,
    };
    runtime.run_frame(&mut host).expect("runs");
}

#[test]
fn the_printer_and_cable_stay_plugged_in_through_a_reset_and_a_restore() {
    let (paper, line) = (Kept::default(), Kept::default());
    let mut runtime = runtime();
    let fresh = runtime.snapshot().expect("saves");
    assert!(
        runtime
            .connect_printer(PortOutput::new(paper.clone()))
            .is_none()
    );
    assert!(
        runtime
            .connect_serial(PortOutput::new(line.clone()))
            .is_none()
    );
    for how in 0..3 {
        match how {
            1 => runtime.reset(ResetKind::Hard),
            2 => runtime.restore(&fresh).expect("loads"),
            _ => {}
        }
        run_frame(&mut runtime);
        assert_eq!((paper.take(), line.take()), (b"P".into(), b"S".into()));
    }

    assert!(runtime.disconnect_printer().is_some());
    assert!(runtime.disconnect_serial().is_some());
    runtime.reset(ResetKind::Hard);
    run_frame(&mut runtime);
    assert_eq!((paper.take(), line.take()), (vec![], vec![]));
}

/// The cable is this session's, so it isn't there because the save had one.
#[test]
fn a_save_made_with_a_cable_loads_without_one() {
    let mut runtime = runtime();
    runtime.connect_serial(PortOutput::new(Kept::default()));
    run_frame(&mut runtime);
    let save = runtime.snapshot().expect("saves");
    let goes = |runtime: &mut EinsteinRuntime| {
        runtime.machine_mut().expect("machine").poke(0x9001, b'!');
        run_frame(runtime);
        run_frame(runtime);
        runtime.machine().expect("machine").peek(0x9000) & 1 != 0
    };
    assert!(goes(&mut runtime), "down the cable");
    runtime.disconnect_serial();
    runtime.restore(&save).expect("loads");
    assert!(!goes(&mut runtime), "still waiting");
}

/// A disk that is full.
struct Full;

impl Write for Full {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::other("no room"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn an_output_that_fails_takes_its_device_off_line() {
    let mut runtime = runtime();
    runtime.connect_printer(PortOutput::new(Full));
    runtime.connect_serial(PortOutput::new(Full));
    assert_eq!(
        (runtime.printer_error(), runtime.serial_error()),
        (None, None)
    );
    for _ in 0..2 {
        run_frame(&mut runtime);
        assert_eq!(runtime.printer_error(), Some("no room"));
        assert_eq!(runtime.serial_error(), Some("no room"));
        let machine = runtime.machine().expect("machine");
        assert!(!machine.serial_line_connected());
        runtime.reset(ResetKind::Hard);
    }
}
