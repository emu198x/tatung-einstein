//! Typing at the real MOS, XtalDOS and Xtal BASIC, and reading their screens.
//!
//! Gated on ROM and disk assets: set `EMU198X_EINSTEIN_BIOS` to the MOS and
//! `EMU198X_EINSTEIN_XTALDOS` to a `.dsk` of Tatung's XtalDOS 1.31 master disk.

use std::env;
use std::fs;

use emu198x_machine_tatung_einstein::{Einstein, Modifier};

/// Where a character is on the keyboard, and whether it needs SHIFT.
fn key(character: char) -> (usize, u8, bool) {
    match character {
        '\n' => (0, 5, false),
        ' ' => (0, 6, false),
        '"' => (4, 5, true),
        '#' => (4, 4, true),
        ';' => (2, 2, false),
        '+' => (2, 2, true),
        '.' => (3, 1, false),
        ':' => (2, 3, false),
        '0' => (1, 7, false),
        '1' => (4, 6, false),
        '2' => (4, 5, false),
        '3' => (4, 4, false),
        '4' => (4, 3, false),
        'A' => (6, 6, false),
        'B' => (7, 2, false),
        'C' => (7, 4, false),
        'D' => (6, 4, false),
        'E' => (5, 4, false),
        'F' => (6, 3, false),
        'G' => (6, 2, false),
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
        'W' => (5, 5, false),
        'X' => (7, 5, false),
        'Y' => (5, 1, false),
        _ => panic!("no key for {character:?}"),
    }
}

pub fn run(machine: &mut Einstein, frames: u32) {
    for _ in 0..frames {
        machine.run_frame();
    }
}

/// Types `text`, then waits for the disk.
pub fn enter(machine: &mut Einstein, text: &str, frames: u32) {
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
pub fn screen(machine: &Einstein) -> Vec<String> {
    let lines = machine.vdp().vram()[0x3C00..0x3C00 + 24 * 40].chunks(40);
    lines
        .map(|line| {
            let text: String = line.iter().map(|&c| char::from(c)).collect();
            text.trim().to_owned()
        })
        .collect()
}

pub fn shows(machine: &Einstein, text: &str) -> bool {
    screen(machine).iter().any(|line| line.contains(text))
}

/// The paths are set, or the test is skipped.
pub fn assets() -> Option<(Vec<u8>, Vec<u8>)> {
    let read = |name| fs::read(env::var_os(name)?).ok();
    Some((
        read("EMU198X_EINSTEIN_BIOS")?,
        read("EMU198X_EINSTEIN_XTALDOS")?,
    ))
}

/// A machine with XtalDOS started from a write-protected disk.
pub fn xtaldos(mos: &[u8], system: &[u8]) -> Einstein {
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

pub fn basic(mos: &[u8], system: &[u8]) -> Einstein {
    let mut machine = xtaldos(mos, system);
    enter(&mut machine, "XBAS\n", 900);
    assert!(shows(&machine, "Xtal BASIC"), "{:?}", screen(&machine));
    machine
}
