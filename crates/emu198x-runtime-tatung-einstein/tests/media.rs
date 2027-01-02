use emu198x_runtime_tatung_einstein::{EinsteinRuntime, Model};
use emu198x_shell::{MachineCore, MachineError, MediaImage, MediaKind, MediaSet, ResetKind};

const SECTOR_SIZE: usize = 512;
const DRIVES: [&str; 4] = ["floppy-0", "floppy-1", "floppy-2", "floppy-3"];

/// Build a minimal extended CPCEMU DSK whose sectors each contain a distinct
/// marker. This exercises the same container path as Einstein TOSEC media.
fn synthetic_dsk(tracks: u8, sectors: u8) -> Vec<u8> {
    let track_len = 256 + usize::from(sectors) * SECTOR_SIZE;
    let mut dsk = vec![0; 256 + usize::from(tracks) * track_len];
    dsk[..23].copy_from_slice(b"EXTENDED CPC DSK File\r\n");
    dsk[0x30] = tracks;
    dsk[0x31] = 1;
    for track in 0..usize::from(tracks) {
        dsk[0x34 + track] = (track_len / 256) as u8;
    }

    let mut offset = 0x100;
    for track in 0..tracks {
        dsk[offset..offset + 12].copy_from_slice(b"Track-Info\r\n");
        dsk[offset + 0x10] = track;
        dsk[offset + 0x14] = 2;
        dsk[offset + 0x15] = sectors;
        for sector in 0..sectors {
            let descriptor = offset + 0x18 + usize::from(sector) * 8;
            dsk[descriptor] = track;
            dsk[descriptor + 2] = sector;
            dsk[descriptor + 3] = 2;
            dsk[descriptor + 6] = (SECTOR_SIZE & 0xff) as u8;
            dsk[descriptor + 7] = (SECTOR_SIZE >> 8) as u8;
            let data = offset + 256 + usize::from(sector) * SECTOR_SIZE;
            dsk[data..data + SECTOR_SIZE].fill(track ^ (sector << 4) ^ 0x5a);
        }
        offset += track_len;
    }
    dsk
}

fn loaded_runtime() -> EinsteinRuntime {
    EinsteinRuntime::new(Model::Einstein, vec![0; 8 * 1024]).expect("runtime should construct")
}

#[test]
fn profile_has_a_slot_for_each_drive_the_controller_selects() {
    let runtime = loaded_runtime();
    let slots = &runtime.profile().media_slots;
    assert!(slots.iter().map(|slot| slot.id.as_ref()).eq(DRIVES));
    assert!(slots.iter().all(|slot| slot.kind == MediaKind::Disk));
}

#[test]
fn runtime_loads_dsk_and_preserves_sector_contents_across_reset() {
    let mut runtime = loaded_runtime();
    let dsk = synthetic_dsk(5, 10);
    let mut media = MediaSet::new();
    media.push(MediaImage::new("floppy-0", MediaKind::Disk, &dsk));

    runtime.load_media(&media).expect("DSK should load");
    let marker = 3_u8 ^ (7 << 4) ^ 0x5a;
    let sector_offset = (3 * 10 + 7) * SECTOR_SIZE;
    assert_eq!(
        runtime
            .machine()
            .expect("machine")
            .disk(0)
            .expect("disk")
            .data()[sector_offset],
        marker
    );

    runtime.reset(ResetKind::Hard);
    assert_eq!(
        runtime
            .machine()
            .expect("machine after reset")
            .disk(0)
            .expect("disk after reset")
            .data()[sector_offset],
        marker
    );
}

#[test]
fn runtime_rejects_bad_dsk_and_supports_eject() {
    let mut runtime = loaded_runtime();
    let bad = b"not a disk";
    let mut media = MediaSet::new();
    media.push(MediaImage::new("floppy-0", MediaKind::Disk, bad));
    let err = runtime.load_media(&media).expect_err("bad DSK should fail");
    assert!(matches!(err, MachineError::InvalidMedia { ref slot, .. } if slot == "floppy-0"));

    let dsk = synthetic_dsk(1, 1);
    let mut media = MediaSet::new();
    media.push(MediaImage::new("floppy-0", MediaKind::Disk, &dsk));
    runtime.load_media(&media).expect("DSK should load");
    runtime.eject_media("floppy-0").expect("eject should work");
    assert!(runtime.machine().expect("machine").disk(0).is_none());
}

/// A disk that is not a plain grid comes back from a save with every sector as
/// it was recorded.
#[test]
fn a_save_keeps_a_disk_with_unusual_sectors() {
    let mut runtime = loaded_runtime();
    let mut dsk = synthetic_dsk(2, 3);
    dsk[0x11A] = 200; // An ID out of sequence
    dsk[0x11D] = 0x40; // A deleted-data mark
    let mut media = MediaSet::new();
    media.push(MediaImage::new("floppy-0", MediaKind::Disk, &dsk));
    runtime.load_media(&media).expect("DSK should load");

    let sectors = |runtime: &EinsteinRuntime| {
        let machine = runtime.machine().expect("machine");
        let disk = machine.disk(0).expect("disk");
        [0, 1].map(|track| disk.recorded_track(track, 0).expect("track").to_vec())
    };
    let save = runtime.snapshot().expect("saves");
    let mut loaded = loaded_runtime();
    loaded.restore(&save).expect("loads");
    assert_eq!(sectors(&loaded), sectors(&runtime));
    assert_eq!(sectors(&loaded)[0][0].id(), [0, 0, 200, 2]);
    assert!(sectors(&loaded)[0][0].is_deleted());
}

fn load(runtime: &mut EinsteinRuntime, dsk: &[u8], writable: bool) {
    load_into(runtime, "floppy-0", dsk, writable);
}

fn load_into(runtime: &mut EinsteinRuntime, slot: &'static str, dsk: &[u8], writable: bool) {
    let mut media = MediaSet::new();
    media.push(MediaImage::new(slot, MediaKind::Disk, dsk).writable(writable));
    runtime.load_media(&media).expect("DSK should load");
}

/// A MOS that fills sector 0 of track 0 of a drive with `$A5`.
///
/// ```text
///       LD SP,$F000
///       LD A,$01 : OUT ($23),A    ; drive 0, or as `select` says
///       LD A,$00 : OUT ($18),A    ; Restore
///       CALL wait
///       LD A,$00 : OUT ($1A),A    ; sector 0
///       LD A,$A0 : OUT ($18),A    ; Write Sector
/// data: IN A,($18) : BIT 0,A : JR Z,done
///       BIT 1,A : JR Z,data
///       LD A,$A5 : OUT ($1B),A : JR data
/// done: JR done
/// wait: LD B,0 : DJNZ $           ; let the command start
/// busy: IN A,($18) : BIT 0,A : JR NZ,busy
///       RET
/// ```
fn writing_runtime() -> EinsteinRuntime {
    writing_to(0x01)
}

fn writing_to(select: u8) -> EinsteinRuntime {
    let mut rom = vec![0; 8 * 1024];
    let program = [
        0x31, 0x00, 0xF0, 0x3E, select, 0xD3, 0x23, 0x3E, 0x00, 0xD3, 0x18, 0xCD, 0x28, 0x00, 0x3E,
        0x00, 0xD3, 0x1A, 0x3E, 0xA0, 0xD3, 0x18, 0xDB, 0x18, 0xCB, 0x47, 0x28, 0x0A, 0xCB, 0x4F,
        0x28, 0xF6, 0x3E, 0xA5, 0xD3, 0x1B, 0x18, 0xF0, 0x18, 0xFE, 0x06, 0x00, 0x10, 0xFE, 0xDB,
        0x18, 0xCB, 0x47, 0x20, 0xFA, 0xC9,
    ];
    rom[..program.len()].copy_from_slice(&program);
    EinsteinRuntime::new(Model::Einstein, rom).expect("runtime should construct")
}

fn run(runtime: &mut EinsteinRuntime, frames: u64) {
    use emu198x_shell::{HostIo, MachineTime, NullAudioSink, NullFrameSink, NullTraceSink};
    let target = MachineTime::new(runtime.time().get() + frames * Model::Einstein.frame_ticks());
    let mut host = HostIo {
        input_events: &[],
        frame_sink: &mut NullFrameSink,
        audio_sink: &mut NullAudioSink,
        trace_sink: &mut NullTraceSink,
    };
    runtime.run_until(target, &mut host).expect("runs");
}

/// The first bytes of the first sector of an exported disk.
fn first_sector(dsk: &[u8]) -> &[u8] {
    &dsk[0x200..0x400]
}

#[test]
fn what_the_machine_wrote_is_exported_and_loads_again() {
    let dsk = synthetic_dsk(5, 10);
    let mut runtime = writing_runtime();
    load(&mut runtime, &dsk, true);
    run(&mut runtime, 150);
    let export = runtime.export_media("floppy-0", "dsk").expect("exports");
    assert_eq!(first_sector(&export), [0xA5; 512]);
    assert_eq!(export[0x400..0x600], dsk[0x400..0x600], "the next sector");
    assert!(runtime.export_media("floppy-0", "edsk").expect("exports") == export);

    let mut fresh = loaded_runtime();
    load(&mut fresh, &export, false);
    assert!(fresh.export_media("floppy-0", "dsk").expect("exports") == export);

    // A saved state and a reset both keep it.
    let save = runtime.snapshot().expect("saves");
    fresh.restore(&save).expect("loads");
    assert!(fresh.export_media("floppy-0", "dsk").expect("exports") == export);
    fresh.reset(ResetKind::Hard);
    assert!(fresh.export_media("floppy-0", "dsk").expect("exports") == export);
}

/// A disk is protected unless it is loaded as writable, as on other machines.
/// The setting lasts through a reset, and applies to a disk loaded before the
/// ROM.
#[test]
fn a_disk_is_write_protected_unless_asked() {
    let dsk = synthetic_dsk(5, 10);
    for writable in [false, true] {
        let mut runtime = writing_runtime();
        load(&mut runtime, &dsk, writable);
        runtime.reset(ResetKind::Hard);
        run(&mut runtime, 150);
        let export = runtime.export_media("floppy-0", "dsk").expect("exports");
        let changed = first_sector(&export) != first_sector(&dsk);
        assert_eq!(changed, writable);

        let mut early = EinsteinRuntime::blank(Model::Einstein);
        load(&mut early, &dsk, writable);
        assert!(early.export_media("floppy-0", "dsk").is_err(), "no machine");
        early.set_rom(vec![0; 8 * 1024]).expect("a ROM");
        let disk = early.machine().and_then(|machine| machine.disk(0));
        assert_eq!(disk.expect("a disk").is_write_protected(), !writable);
    }
}

#[test]
fn an_export_that_cannot_be_made_is_refused() {
    let mut runtime = loaded_runtime();
    let capability = emu198x_shell::capability::ids::MEDIA_EXPORT;
    let capability = emu198x_shell::known_capability(capability);
    assert!(runtime.capabilities().contains(&capability));
    assert!(matches!(
        runtime.export_media("floppy-0", "dsk"),
        Err(MachineError::InvalidMedia { .. })
    ));
    load(&mut runtime, &synthetic_dsk(1, 1), false);
    assert!(runtime.export_media("floppy-0", "dsk").is_ok());
    assert!(matches!(
        runtime.export_media("floppy-0", "trd"),
        Err(MachineError::InvalidMedia { .. })
    ));
    assert!(matches!(
        runtime.export_media("floppy-4", "dsk"),
        Err(MachineError::UnknownMediaSlot { .. })
    ));
}

/// Four disks as an export writes them. Each has another number of tracks, so
/// none can pass for another.
fn different_disks() -> [Vec<u8>; 4] {
    [3, 4, 5, 6].map(|tracks| {
        let mut runtime = loaded_runtime();
        load(&mut runtime, &synthetic_dsk(tracks, 10), false);
        runtime.export_media("floppy-0", "dsk").expect("exports")
    })
}

/// Every drive loads, protects, exports, saves, keeps and ejects its own disk.
#[test]
fn each_drive_has_a_disk_of_its_own() {
    let disks = different_disks();
    let export = |runtime: &EinsteinRuntime, slot| runtime.export_media(slot, "dsk");
    for (drive, slot) in DRIVES.into_iter().enumerate() {
        for writable in [false, true] {
            let mut runtime = writing_to(1 << drive);
            for (slot, disk) in DRIVES.into_iter().zip(&disks) {
                assert!(export(&runtime, slot).is_err(), "{slot} is empty");
                load_into(&mut runtime, slot, disk, writable);
            }
            run(&mut runtime, 150);
            let save = runtime.snapshot().expect("saves");
            runtime.reset(ResetKind::Hard);
            let mut restored = EinsteinRuntime::blank(Model::Einstein);
            restored.restore(&save).expect("loads");
            for runtime in [&runtime, &restored] {
                for (other, disk) in DRIVES.into_iter().zip(&disks) {
                    let mut expected = disk.clone();
                    if writable && other == slot {
                        expected[0x200..0x400].fill(0xA5);
                    }
                    let export = export(runtime, other).expect("exports");
                    assert!(export == expected, "{other} after writing to {slot}");
                }
            }
            runtime.eject_media(slot).expect("ejects");
            for other in DRIVES {
                assert_eq!(export(&runtime, other).is_err(), other == slot);
            }
        }
    }
}

/// Disks loaded before the ROM wait for it, each for its own drive.
#[test]
fn disks_loaded_before_the_rom_go_into_their_drives() {
    let disks = different_disks();
    let mut runtime = EinsteinRuntime::blank(Model::Einstein);
    for (drive, slot) in DRIVES.into_iter().enumerate() {
        load_into(&mut runtime, slot, &disks[drive], drive == 1);
    }
    runtime.eject_media("floppy-2").expect("ejects");
    runtime.set_rom(vec![0; 8 * 1024]).expect("a ROM");
    for (drive, slot) in DRIVES.into_iter().enumerate() {
        let machine = runtime.machine().expect("machine");
        let Some(disk) = machine.disk(drive) else {
            assert_eq!(slot, "floppy-2");
            continue;
        };
        assert_eq!(disk.is_write_protected(), drive != 1);
        assert!(runtime.export_media(slot, "dsk").expect("exports") == disks[drive]);
    }
}

/// Two disks are loaded together, and a bad one leaves both drives alone.
#[test]
fn a_set_with_a_bad_disk_loads_nothing() {
    let dsk = synthetic_dsk(2, 10);
    let mut runtime = loaded_runtime();
    for (second, loads) in [(&b"not a disk"[..], false), (&dsk[..], true)] {
        let mut media = MediaSet::new();
        media.push(MediaImage::new("floppy-0", MediaKind::Disk, &dsk));
        media.push(MediaImage::new("floppy-1", MediaKind::Disk, second));
        assert_eq!(runtime.load_media(&media).is_ok(), loads);
        for drive in 0..2 {
            let machine = runtime.machine().expect("machine");
            assert_eq!(machine.disk(drive).is_some(), loads);
        }
    }
}
