//! Saves from earlier versions still load.
//!
//! `fixtures/save-v10/tatung-einstein.state` was made by 0.49.6 from crates.io,
//! the last version without an 8251 or a PIO. Its ROM is this program, written
//! for the test:
//!
//! ```text
//!       LD SP,$F000
//!       LD A,$01 : LD I,A : IM 2
//!       ; Each value to its port, as the MOS sets them: $47 and 13 to $28 and
//!       ; $29, $CE and $27 to $11, and $10, $0F and $87 to $31
//!       LD A,$5A : LD ($9000),A
//!       EI
//! wait: LD A,($9001) : OR A : JR Z,wait      ; the save was made here
//!       XOR A : LD ($9001),A
//!       LD A,'E' : OUT ($30),A
//! ack:  LD A,($9002) : OR A : JR Z,ack       ; until the printer has it
//!       XOR A : LD ($9002),A
//!       LD A,'!' : OUT ($30),A
//! busy: IN A,($11) : RRCA : JR NC,busy
//!       LD A,'S' : OUT ($10),A
//!       JR wait
//!       ; The PIO's handler, whose address is at $0110
//!       PUSH AF : LD A,1 : LD ($9002),A : POP AF : EI : RETI
//! ```
//!
//! `fixtures/save-v9/tatung-einstein.state` was made by 0.49.5 from crates.io,
//! the last version whose four drives shared one head position. The disk in
//! drive 0 has one sector on each track, filled with the track's number. The
//! ROM is this program, written for the test:
//!
//! ```text
//!       LD SP,$F000
//!       LD A,$01 : OUT ($23),A    ; drive 0
//!       LD A,$00 : OUT ($18),A    ; Restore
//!       CALL wait
//!       LD A,$07 : OUT ($1B),A
//!       LD A,$10 : OUT ($18),A    ; Seek to track 7
//!       CALL wait
//! loop: LD A,$01 : OUT ($23),A    ; drive 0 again, with no seek
//!       LD A,$01 : OUT ($1A),A
//!       LD A,$80 : OUT ($18),A    ; Read Sector
//! data: IN A,($18) : BIT 0,A : JR Z,loop
//!       BIT 1,A : JR Z,data
//!       IN A,($1B) : LD ($9000),A : JR data
//! wait: LD B,0 : DJNZ $
//! busy: IN A,($18) : BIT 0,A : JR NZ,busy
//!       RET
//! ```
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

mod common;

use common::Kept;
use emu198x_runtime_tatung_einstein::{EinsteinRuntime, Model, PortOutput};
use emu198x_shell::{
    HostIo, MachineCore, MachineTime, NullAudioSink, NullFrameSink, NullTraceSink,
};

const SAVE_V10: &[u8] = include_bytes!("fixtures/save-v10/tatung-einstein.state");
const SAVE_V9: &[u8] = include_bytes!("fixtures/save-v9/tatung-einstein.state");
const SAVE_V7: &[u8] = include_bytes!("fixtures/save-v7/tatung-einstein.state");

/// What a program set up before the save, as the MOS does, it finds set up.
#[test]
fn a_version_10_save_carries_on_to_print_and_send() {
    assert_eq!(SAVE_V10[0], 10);
    let (paper, line) = (Kept::default(), Kept::default());
    let mut runtime = EinsteinRuntime::blank(Model::Einstein);
    runtime.connect_printer(PortOutput::new(paper.clone()));
    runtime.connect_serial(PortOutput::new(line.clone()));
    runtime.restore(SAVE_V10).expect("loads");
    run(&mut runtime, 200_000);
    assert_eq!((paper.take(), line.take()), (vec![], vec![]));
    let machine = runtime.machine_mut().expect("machine");
    assert_eq!(machine.peek(0x9000), 0x5A, "as it was saved");
    machine.poke(0x9001, 1);
    run(&mut runtime, 200_000);
    assert_eq!((paper.take(), line.take()), (b"E!".into(), b"S".into()));
}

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

    run(&mut runtime, 200_000);
    // A channel in reset reads 0. The stick still reads as it did.
    assert_eq!(seen(&runtime), [0x5A, 0x00, 0xC0]);

    // Saving it again gives a current save, which carries on the same way.
    let current = runtime.snapshot().expect("saves");
    assert_eq!(current[0], 11);
    let mut again = EinsteinRuntime::blank(Model::Einstein);
    again.restore(&current).expect("version 11 loads");
    assert_eq!(again.snapshot().expect("saves"), current);
}

/// Drive 0's head is where the save left it. Version 8 differs only in the
/// disks it can hold, and it can hold this one.
#[test]
fn a_version_8_or_9_save_carries_on_reading_the_same_track() {
    assert_eq!(SAVE_V9[0], 9);
    let mut version_8 = SAVE_V9.to_vec();
    version_8[0] = 8;
    for save in [&version_8, SAVE_V9] {
        let mut runtime = EinsteinRuntime::blank(Model::Einstein);
        runtime.restore(save).expect("loads");
        for _ in 0..2 {
            let machine = runtime.machine_mut().expect("machine");
            assert_eq!(machine.peek(0x9000), 7, "as it was saved");
            machine.poke(0x9000, 0xFF);
            run(&mut runtime, 1_000_000);
            let machine = runtime.machine().expect("machine");
            assert_eq!(machine.peek(0x9000), 7, "read since");

            // And the same again from a current save.
            let current = runtime.snapshot().expect("saves");
            assert_eq!(current[0], 11);
            runtime = EinsteinRuntime::blank(Model::Einstein);
            runtime.restore(&current).expect("version 11 loads");
            assert_eq!(runtime.snapshot().expect("saves"), current);
        }
    }
}

fn run(runtime: &mut EinsteinRuntime, tstates: u64) {
    let mut host = HostIo {
        input_events: &[],
        frame_sink: &mut NullFrameSink,
        audio_sink: &mut NullAudioSink,
        trace_sink: &mut NullTraceSink,
    };
    let target = MachineTime::new(runtime.time().get() + tstates);
    runtime.run_until(target, &mut host).expect("runs");
}
