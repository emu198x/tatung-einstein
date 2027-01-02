//! Prints and uses the serial port from the real XtalDOS and Xtal BASIC.
//!
//! Needs the assets `common` describes, with `SOUND.ASC` on the disk. Then run
//! with `--ignored`.

mod common;

use common::{assets, basic, enter, run, screen, shows, xtaldos};
use emu198x_machine_tatung_einstein::Einstein;

/// What the machine printed and sent, as text with bare line feeds.
fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes)
        .expect("plain text")
        .replace('\r', "")
}

#[test]
#[ignore = "FIXTURE: needs the Einstein MOS and an XtalDOS disk — run with --ignored"]
fn basic_prints_and_lists_to_the_printer() {
    let Some((mos, system)) = assets() else {
        emu198x_test_skip::skip!(
            "not staged: set EMU198X_EINSTEIN_BIOS and EMU198X_EINSTEIN_XTALDOS"
        );
    };
    let mut machine = basic(&mos, &system);
    machine.connect_printer(true);
    enter(&mut machine, "PRINT#1;\"EINSTEIN 123\"\n", 50);
    assert_eq!(text(machine.take_printed()), "EINSTEIN 123\n");
    enter(&mut machine, "10 PRINT \"PAPER\"\n", 50);
    enter(&mut machine, "PRINT#1:LIST\n", 100);
    let listing = text(machine.take_printed());
    assert!(listing.contains("10 PRINT \"PAPER\"\n"), "{listing:?}");
    enter(&mut machine, "RUN\n", 50);
    assert!(shows(&machine, "PAPER"), "{:?}", screen(&machine));
    assert!(machine.take_printed().is_empty(), "the screen again");
}

/// XtalDOS's `COPY` to the printer sends the file `COPY` puts on a disk.
#[test]
#[ignore = "FIXTURE: needs the Einstein MOS and an XtalDOS disk — run with --ignored"]
fn xtaldos_copies_a_file_to_the_printer_and_the_serial_port() {
    let Some((mos, system)) = assets() else {
        emu198x_test_skip::skip!(
            "not staged: set EMU198X_EINSTEIN_BIOS and EMU198X_EINSTEIN_XTALDOS"
        );
    };
    let mut machine = xtaldos(&mos, &system);
    machine.connect_printer(true);
    machine.connect_serial_line(true);
    enter(&mut machine, "COPY SOUND.ASC TO LST:\n", 1500);
    let printed = text(machine.take_printed());
    assert!(printed.len() > 700, "{printed:?} {:?}", screen(&machine));
    enter(&mut machine, "COPY SOUND.ASC TO SRL:\n", 1500);
    let sent = text(machine.drain_serial_output());
    assert_eq!(sent, printed, "{:?}", screen(&machine));
}

#[test]
#[ignore = "FIXTURE: needs the Einstein MOS and an XtalDOS disk — run with --ignored"]
fn basic_talks_over_the_serial_port() {
    let Some((mos, system)) = assets() else {
        emu198x_test_skip::skip!(
            "not staged: set EMU198X_EINSTEIN_BIOS and EMU198X_EINSTEIN_XTALDOS"
        );
    };
    let mut machine = basic(&mos, &system);
    machine.connect_serial_line(true);
    enter(&mut machine, "PRINT#2;\"CALLING\"\n", 50);
    assert_eq!(text(machine.drain_serial_output()), "CALLING\n");

    enter(&mut machine, "10 INPUT#2;X\n", 50);
    enter(&mut machine, "20 PRINT X+1\n", 50);
    enter(&mut machine, "RUN\n", 50);
    assert!(!shows(&machine, "1235"), "nothing has come yet");
    // BASIC echoes each character, which takes longer than the next takes to
    // arrive at 9600 baud. Whoever is at the far end has to pause.
    for &character in b"1234\r" {
        assert!(machine.queue_serial_input(&[character]));
        run(&mut machine, 1);
    }
    run(&mut machine, 50);
    assert!(shows(&machine, "1235"), "{:?}", screen(&machine));
}

/// As on the board: with no cable, `CTS` holds the 8251 back.
#[test]
#[ignore = "FIXTURE: needs the Einstein MOS and an XtalDOS disk — run with --ignored"]
fn printing_to_an_empty_serial_socket_waits_for_a_cable() {
    let Some((mos, system)) = assets() else {
        emu198x_test_skip::skip!(
            "not staged: set EMU198X_EINSTEIN_BIOS and EMU198X_EINSTEIN_XTALDOS"
        );
    };
    let mut machine: Einstein = basic(&mos, &system);
    enter(&mut machine, "PRINT#2;\"WAITING\"\n", 200);
    assert!(machine.drain_serial_output().is_empty());
    machine.connect_serial_line(true);
    run(&mut machine, 50);
    assert_eq!(text(machine.drain_serial_output()), "WAITING\n");
}
