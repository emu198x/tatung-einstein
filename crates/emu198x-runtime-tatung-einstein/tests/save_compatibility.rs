//! A save from before the machine had a CTC still loads.
//!
//! `fixtures/save-v7/tatung-einstein.state` was made by
//! `emu198x-runtime-tatung-einstein` 0.49.2 from crates.io. Its ROM is this
//! program, written for the test:
//!
//! ```text
//!       LD A,$81 : OUT ($28),A    ; the one CTC byte version 7 kept
//!       XOR A    : OUT ($20),A    ; keyboard interrupt on
//!       LD A,$04 : OUT ($38),A    ; joystick 1 X, held at $C0
//!       LD A,$5A : LD ($9000),A
//! loop: IN A,($28) : LD ($9001),A
//!       IN A,($38) : LD ($9002),A
//!       JR loop
//! ```

use emu198x_runtime_tatung_einstein::{EinsteinRuntime, Model};
use emu198x_shell::{
    HostIo, MachineCore, MachineTime, NullAudioSink, NullFrameSink, NullTraceSink,
};

const SAVE_V7: &[u8] = include_bytes!("fixtures/save-v7/tatung-einstein.state");

#[test]
fn a_version_7_save_carries_on_with_the_ctc_reset() {
    let mut runtime = EinsteinRuntime::blank(Model::Einstein);
    runtime.restore(SAVE_V7).expect("version 7 loads");
    let seen = |runtime: &EinsteinRuntime| {
        let machine = runtime.machine().expect("machine");
        [0x9000, 0x9001, 0x9002].map(|address| machine.peek(address))
    };
    assert_eq!(seen(&runtime), [0x5A, 0x81, 0xC0], "as it was saved");
    assert!((0..4).all(|channel| !runtime.machine().expect("machine").ctc().running(channel)));

    let time = runtime.time();
    runtime
        .run_until(
            MachineTime::new(time.get() + 200_000),
            &mut HostIo {
                input_events: &[],
                frame_sink: &mut NullFrameSink,
                audio_sink: &mut NullAudioSink,
                trace_sink: &mut NullTraceSink,
            },
        )
        .expect("runs");
    // A channel in reset reads 0. The stick still reads as it did.
    assert_eq!(seen(&runtime), [0x5A, 0x00, 0xC0]);

    // Saving it again gives a current save, which carries on the same way.
    let current = runtime.snapshot().expect("saves");
    assert_eq!(current[0], 9);
    let mut again = EinsteinRuntime::blank(Model::Einstein);
    again.restore(&current).expect("version 9 loads");
    assert_eq!(again.snapshot().expect("saves"), current);

    // Version 8 differs only in the disks it can hold, and this has none.
    let mut version_8 = current.clone();
    version_8[0] = 8;
    again.restore(&version_8).expect("version 8 loads");
    assert_eq!(again.snapshot().expect("saves"), current);
}
