//! Saves a program with the real MOS, XtalDOS and Xtal BASIC, exports the disk,
//! and loads the program from the export in another machine.
//!
//! Gated on ROM and disk assets: set `EMU198X_EINSTEIN_BIOS` to the MOS and
//! `EMU198X_EINSTEIN_XTALDOS` to a `.dsk` of Tatung's XtalDOS 1.31 master disk,
//! with `XBAS.COM` and `BACKUP.COM` on it. Then run with `--ignored`.

use std::env;
use std::fs;

use emu198x_machine_tatung_einstein::{Einstein, Modifier};

/// Where a character is on the keyboard, and whether it needs SHIFT.
fn key(character: char) -> (usize, u8, bool) {
    match character {
        '\n' => (0, 5, false),
        ' ' => (0, 6, false),
        '"' => (4, 5, true),
        '0' => (1, 7, false),
        '1' => (4, 6, false),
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
