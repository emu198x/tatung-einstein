//! Saves a program with the real MOS, XtalDOS and Xtal BASIC, exports the disk,
//! and loads the program from the export in another machine. Copies files and
//! whole disks between two drives.
//!
//! Gated on ROM and disk assets: set `EMU198X_EINSTEIN_BIOS` to the MOS and
//! `EMU198X_EINSTEIN_XTALDOS` to a `.dsk` of Tatung's XtalDOS 1.31 master disk,
//! with `XBAS.COM`, `BACKUP.COM`, `COPY.COM` and `SOUND.ASC` on it. Then run with `--ignored`.

use std::env;
use std::fs;

use emu198x_machine_tatung_einstein::{Einstein, Modifier};

/// Where a character is on the keyboard, and whether it needs SHIFT.
fn key(character: char) -> (usize, u8, bool) {
    match character {
        '\n' => (0, 5, false),
        ' ' => (0, 6, false),
        '"' => (4, 5, true),
        '.' => (3, 1, false),
        ':' => (2, 3, false),
        '0' => (1, 7, false),
        '1' => (4, 6, false),
        '2' => (4, 5, false),
        '3' => (4, 4, false),
        'A' => (6, 6, false),
        'B' => (7, 2, false),
        'C' => (7, 4, false),
        'D' => (6, 4, false),
        'E' => (5, 4, false),
        'F' => (6, 3, false),
        'I' => (1, 0, false),
        'K' => (2, 0, false),
        'L' => (2, 1, false),
        'M' => (7, 0, false),
        'N' => (7, 1, false),
        'O' => (1, 1, false),
        'P' => (1, 2, false),
        'R' => (5, 3, false),
        'S' => (6, 5, false),
        'T' => (5, 2, false),
        'U' => (5, 0, false),
        'V' => (7, 3, false),
        'X' => (7, 5, false),
        'Y' => (5, 1, false),
        _ => panic!("no key for {character:?}"),
    }
}

fn run(machine: &mut Einstein, frames: u32) {
    for _ in 0..frames {
        machine.run_frame();
    }
}

/// Types `text`, then waits for the disk.
fn enter(machine: &mut Einstein, text: &str, frames: u32) {
    for character in text.chars() {
        let (row, column, shift) = key(character);
        machine.set_modifier(Modifier::Shift, shift);
        run(machine, 3);
        machine.press_key(row, column);
        run(machine, 4);
        machine.release_key(row, column);
        run(machine, 3);
        machine.set_modifier(Modifier::Shift, false);
        run(machine, 2);
    }
    run(machine, frames);
}

/// The screen's 24 lines of 40 characters, which XtalDOS keeps at `$3C00`.
fn screen(machine: &Einstein) -> Vec<String> {
    let lines = machine.vdp().vram()[0x3C00..0x3C00 + 24 * 40].chunks(40);
    lines
        .map(|line| {
            let text: String = line.iter().map(|&c| char::from(c)).collect();
            text.trim().to_owned()
        })
        .collect()
}

fn shows(machine: &Einstein, text: &str) -> bool {
    screen(machine).iter().any(|line| line.contains(text))
}

/// The paths are set, or the test is skipped.
fn assets() -> Option<(Vec<u8>, Vec<u8>)> {
    let read = |name| fs::read(env::var_os(name)?).ok();
    Some((
        read("EMU198X_EINSTEIN_BIOS")?,
        read("EMU198X_EINSTEIN_XTALDOS")?,
    ))
}

/// A machine with XtalDOS started from a write-protected disk.
fn xtaldos(mos: &[u8], system: &[u8]) -> Einstein {
    let mut machine = Einstein::new(mos.to_vec());
    run(&mut machine, 300);
    machine.insert_cpc_dsk(0, system).expect("the system disk");
    machine.set_write_protected(0, true);
    machine.set_modifier(Modifier::Control, true);
    run(&mut machine, 3);
    machine.press_key(0, 0);
    run(&mut machine, 6);
    machine.release_key(0, 0);
    run(&mut machine, 30);
    machine.set_modifier(Modifier::Control, false);
    run(&mut machine, 500);
    assert!(shows(&machine, "XtalDOS"), "{:?}", screen(&machine));
    machine
}

fn basic(mos: &[u8], system: &[u8]) -> Einstein {
    let mut machine = xtaldos(mos, system);
    enter(&mut machine, "XBAS\n", 900);
    assert!(shows(&machine, "Xtal BASIC"), "{:?}", screen(&machine));
    machine
}

fn save_and_reload(mos: &[u8], system: &[u8], work_disk: &[u8]) {
    let mut machine = basic(mos, system);
    machine.insert_cpc_dsk(0, work_disk).expect("the work disk");
    enter(&mut machine, "10 PRINT \"EXPORTED\"\n", 50);
    enter(&mut machine, "SAVE \"MARKER\"\n", 600);
    let export = machine.export_cpc_dsk(0).expect("exports");
    assert!(export != work_disk, "{:?}", screen(&machine));

    let mut fresh = basic(mos, system);
    fresh.insert_cpc_dsk(0, &export).expect("the export mounts");
    enter(&mut fresh, "LOAD \"MARKER\"\n", 600);
    enter(&mut fresh, "RUN\n", 100);
    let lines = screen(&fresh);
    assert!(lines.iter().any(|line| line == "EXPORTED"), "{lines:?}");
}

#[test]
#[ignore = "FIXTURE: needs the Einstein MOS and an XtalDOS disk — run with --ignored"]
fn a_program_saved_from_basic_loads_from_the_exported_disk() {
    let Some((mos, system)) = assets() else {
        emu198x_test_skip::skip!(
            "not staged: set EMU198X_EINSTEIN_BIOS and EMU198X_EINSTEIN_XTALDOS"
        );
    };
    let blank = Einstein::blank_cpc_dsk().expect("encodes");
    save_and_reload(&mos, &system, &blank);

    // The same on a disk that isn't a plain grid: its last sector has a
    // deleted-data mark, in the disk's last track.
    let mut odd = blank.clone();
    let last_track = 0x100 + 39 * (0x100 + 10 * 512);
    odd[last_track + 0x18 + 9 * 8 + 5] = 0x40;
    save_and_reload(&mos, &system, &odd);
}

/// `BACKUP` formats a disk of `$11`s and verifies it.
#[test]
#[ignore = "FIXTURE: needs the Einstein MOS and an XtalDOS disk — run with --ignored"]
fn a_disk_formatted_by_xtaldos_exports_and_starts_the_machine() {
    let Some((mos, system)) = assets() else {
        emu198x_test_skip::skip!(
            "not staged: set EMU198X_EINSTEIN_BIOS and EMU198X_EINSTEIN_XTALDOS"
        );
    };
    let mut used = Einstein::blank_cpc_dsk().expect("encodes");
    let (tracks, _) = used[0x100..].as_chunks_mut::<{ 0x100 + 10 * 512 }>();
    for track in tracks {
        track[0x100..].fill(0x11);
    }
    let mut odd = used.clone();
    odd[0x100 + 39 * (0x100 + 10 * 512) + 0x18 + 9 * 8 + 5] = 0x40;

    for disk in [used, odd] {
        let mut machine = xtaldos(&mos, &system);
        enter(&mut machine, "BACKUP\n", 300);
        enter(&mut machine, "F", 100);
        enter(&mut machine, "\n", 300);
        enter(&mut machine, "0", 100);
        machine
            .insert_cpc_dsk(0, &disk)
            .expect("the disk to format");
        enter(&mut machine, "\n", 300);
        enter(&mut machine, "Y", 4000);
        assert!(
            shows(&machine, "Disc Formatted and Verified -- OK"),
            "{:?}",
            screen(&machine)
        );
        let export = machine.export_cpc_dsk(0).expect("exports");

        // The two system tracks are the master disk's. The rest is empty.
        let formatted = sectors(&export);
        assert_eq!(formatted.len(), 400);
        assert!(formatted[..20] == sectors(&system)[..20]);
        assert!(formatted[20..].iter().all(|s| s.1 == [0xE5; 512]));
        xtaldos(&mos, &export);
    }
}

/// The screen after XtalDOS's `DIR` of a drive.
fn directory(machine: &mut Einstein, drive: char) -> Vec<String> {
    enter(machine, &format!("DIR {drive}:\n"), 600);
    screen(machine)
}

#[test]
#[ignore = "FIXTURE: needs the Einstein MOS and an XtalDOS disk — run with --ignored"]
fn xtaldos_copies_a_file_between_two_drives() {
    let Some((mos, system)) = assets() else {
        emu198x_test_skip::skip!(
            "not staged: set EMU198X_EINSTEIN_BIOS and EMU198X_EINSTEIN_XTALDOS"
        );
    };
    let blank = Einstein::blank_cpc_dsk().expect("encodes");

    // Drive 1 empty: XtalDOS starts, and says so when asked for the drive.
    let mut machine = xtaldos(&mos, &system);
    let lines = directory(&mut machine, '1');
    assert!(shows(&machine, "No Drive 1:"), "{lines:?}");

    // From drive 0 to each of the others.
    for (drive, name) in [(1, '1'), (2, '2'), (3, '3')] {
        let mut machine = xtaldos(&mos, &system);
        machine.insert_cpc_dsk(drive, &blank).expect("a blank");
        enter(&mut machine, &format!("COPY SOUND.ASC TO {name}:\n"), 1500);
        let lines = directory(&mut machine, name);
        let listed = format!("{name}: SOUND   .ASC");
        assert!(shows(&machine, &listed), "{lines:?}");
        assert!(sectors(&machine.export_cpc_dsk(0).expect("exports")) == sectors(&system));

        // In a fresh machine, the export has the file in drive 1, and it goes
        // back to a disk in drive 0.
        let export = machine.export_cpc_dsk(drive).expect("exports");
        let mut fresh = xtaldos(&mos, &system);
        fresh.insert_cpc_dsk(1, &export).expect("the export mounts");
        enter(&mut fresh, "COPY\n", 600);
        fresh.insert_cpc_dsk(0, &blank).expect("a blank");
        enter(&mut fresh, "1:SOUND.ASC TO 0:\n", 1500);
        let back = fresh.export_cpc_dsk(0).expect("exports");
        let text = file(&back, b"SOUND   ASC");
        assert_eq!(text.len(), 7 * 128);
        assert!(text == file(&system, b"SOUND   ASC"));
    }
}

#[test]
#[ignore = "FIXTURE: needs the Einstein MOS and an XtalDOS disk — run with --ignored"]
fn xtaldos_backs_up_a_disk_to_the_second_drive() {
    let Some((mos, system)) = assets() else {
        emu198x_test_skip::skip!(
            "not staged: set EMU198X_EINSTEIN_BIOS and EMU198X_EINSTEIN_XTALDOS"
        );
    };
    let mut machine = xtaldos(&mos, &system);
    let blank = Einstein::blank_cpc_dsk().expect("encodes");
    machine.insert_cpc_dsk(1, &blank).expect("a blank");
    enter(&mut machine, "BACKUP\n", 300);
    enter(&mut machine, "B", 100);
    enter(&mut machine, "0", 100);
    enter(&mut machine, "1", 100);
    enter(&mut machine, "\n", 5000);
    let lines = screen(&machine);
    assert!(shows(&machine, "Disc Backed up -- OK"), "{lines:?}");

    let source = machine.export_cpc_dsk(0).expect("exports");
    let copy = machine.export_cpc_dsk(1).expect("exports");
    assert!(sectors(&source) == sectors(&system));
    assert!(sectors(&copy) == sectors(&system));
    basic(&mos, &copy);
}

/// A boot program reads track 20 of drive 0, track 5 of drive 1 and track 20 of
/// drive 0 again with the MOS's read-sector call, to `$A000`, `$A200` and
/// `$A400`. The MOS doesn't seek for the last one.
///
/// ```text
///       LD HL,$1400 : LD DE,$A000 : CALL read
///       LD HL,$0501 : LD DE,$A200 : CALL read
///       LD HL,$1400 : LD DE,$A400 : CALL read
///       JR $
/// read: LD ($FB50),HL             ; drive and track
///       XOR A : LD ($FB52),A      ; sector
///       LD ($FB53),DE             ; destination
///       RST 8 : DEFB $A2 : RET
/// ```
#[test]
#[ignore = "FIXTURE: needs the Einstein MOS and an XtalDOS disk — run with --ignored"]
fn the_mos_reads_the_right_track_when_it_comes_back_to_a_drive() {
    let Some((mos, _)) = assets() else {
        emu198x_test_skip::skip!(
            "not staged: set EMU198X_EINSTEIN_BIOS and EMU198X_EINSTEIN_XTALDOS"
        );
    };
    // The MOS's boot header: load at $9000 to $9200, start at $9007.
    let program = [
        0x00, 0x90, 0x00, 0x92, 0x07, 0x90, 0x00, //
        0x21, 0x00, 0x14, 0x11, 0x00, 0xA0, 0xCD, 0x24, 0x90, //
        0x21, 0x01, 0x05, 0x11, 0x00, 0xA2, 0xCD, 0x24, 0x90, //
        0x21, 0x00, 0x14, 0x11, 0x00, 0xA4, 0xCD, 0x24, 0x90, //
        0x18, 0xFE, //
        0x22, 0x50, 0xFB, 0xAF, 0x32, 0x52, 0xFB, 0xED, 0x53, 0x53, 0xFB, 0xCF, 0xA2, 0xC9,
    ];
    let mut machine = Einstein::new(mos);
    run(&mut machine, 300);
    for drive in 0..2_u8 {
        let track = |track| vec![track + 100 * drive; 10 * 512];
        let mut data: Vec<u8> = (0..40).flat_map(track).collect();
        data[..program.len()].copy_from_slice(&program);
        // Sector IDs from 0, as the MOS wants.
        let mut dsk = Einstein::blank_cpc_dsk().expect("encodes");
        for (track, bytes) in data.chunks(10 * 512).enumerate() {
            let start = 0x200 + track * (0x100 + 10 * 512);
            dsk[start..start + 10 * 512].copy_from_slice(bytes);
        }
        machine.insert_cpc_dsk(drive.into(), &dsk).expect("a disk");
    }
    machine.set_modifier(Modifier::Control, true);
    run(&mut machine, 3);
    machine.press_key(0, 0);
    run(&mut machine, 6);
    machine.release_key(0, 0);
    run(&mut machine, 30);
    machine.set_modifier(Modifier::Control, false);
    run(&mut machine, 500);
    let read = [0xA000, 0xA200, 0xA400].map(|address| machine.peek(address));
    assert_eq!(read, [20, 105, 20]);
}

/// A file's records, by way of the directory on track 2: 2 KB blocks counted
/// from there, and 128-byte records.
fn file(dsk: &[u8], name: &[u8; 11]) -> Vec<u8> {
    let data: Vec<u8> = sectors(dsk).into_iter().flat_map(|s| s.1).collect();
    let data = &data[2 * 10 * 512..];
    let entry = data[..2048].chunks(32).find(|entry| {
        let letters = entry[1..12].iter().map(|c| c & 0x7F);
        entry[0] == 0 && letters.eq(name.iter().copied())
    });
    let entry = entry.expect("the file is in the directory");
    let blocks = entry[16..].iter().filter(|&&block| block != 0);
    let mut file: Vec<u8> = blocks
        .flat_map(|&block| &data[usize::from(block) * 2048..][..2048])
        .copied()
        .collect();
    file.truncate(usize::from(entry[15]) * 128);
    file
}

/// Every sector's track and ID, and its data, in that order.
fn sectors(dsk: &[u8]) -> Vec<((u8, u8), Vec<u8>)> {
    let image = format198x_amstrad_cpc_dsk::parse(dsk).expect("a DSK");
    let tracks = image.tracks.into_iter().flatten();
    let mut sectors: Vec<_> = tracks
        .flat_map(|track| track.sectors)
        .map(|sector| ((sector.c, sector.id), sector.data))
        .collect();
    sectors.sort_unstable();
    sectors
}
