# tatung-einstein

The Tatung Einstein TC-01 home computer: its board and a headless runtime, as
Rust crates you can use on their own.

| Crate | What it is | Registry |
|---|---|---|
| [`emu198x-machine-tatung-einstein`](https://github.com/emu198x/tatung-einstein/tree/main/crates/emu198x-machine-tatung-einstein) | The board: Z80, TMS9918A, AY-3-8910 and WD1770 wired together | [crates.io](https://crates.io/crates/emu198x-machine-tatung-einstein) |
| [`emu198x-runtime-tatung-einstein`](https://github.com/emu198x/tatung-einstein/tree/main/crates/emu198x-runtime-tatung-einstein) | The profile catalogue and the headless runtime wrapper | [crates.io](https://crates.io/crates/emu198x-runtime-tatung-einstein) |

Part of [Emu198x](https://emu198x.github.io/), a family of cycle-accurate
retro-computing emulators. The Emu198x Tatung Einstein binary and the browser
fleet use these crates.

## What it models

This is a whole machine, not a single chip. `emu198x-machine-tatung-einstein`
wires together:

- **CPU:** a Z80A at 4 MHz.
- **Video:** a TMS9918A with 16 KB of VRAM. The VDP's 5.369318 MHz dot clock
  runs against the 4 MHz CPU through an exact-ratio accumulator, not the 3:2
  counter that the 3.58 MHz machines use.
- **Sound:** an AY-3-8910 at 2 MHz.
- **Memory:** 64 KB of RAM. The 8 KB X-TAL MOS ROM sits in a window that
  decodes the lower 32 KB, and an access to port `$24` toggles it in and out.
- **Keyboard:** an 8 by 8 matrix hung off the AY's I/O ports. A 50 Hz
  keyboard interrupt, vector `$F7`, drives the MOS scan.
- **Floppy:** a WD1770 at ports `$18-$1B` with drive select at `$23`, and a
  CPCEMU DSK reader.
- **Analogue joysticks:** an ADC0844 at port `$38`.

`emu198x-runtime-tatung-einstein` bridges the board to the Emu198x shell and
saves and restores the live machine.

The crates take the MOS ROM from the caller. None ships a ROM.

They model the TC-01 as the source describes it. The source does not
distinguish board or chip revisions, and I have not checked whether any
revision behaves differently.

The runtime recognises the ROMs in MAME's `einstein` set by checksum, so it
finds them in the ROM directory as zips or loose files under any name.

## Using it

```rust
use emu198x_machine_tatung_einstein::Einstein;

// An 8 KB ROM image. This one is blank; the real X-TAL MOS goes here.
let rom = vec![0u8; 0x2000];

let mut einstein = Einstein::new(rom);
let tstates = einstein.run_frame();
let pixels = einstein.framebuffer();
```

The API documentation is on docs.rs for the
[board](https://docs.rs/emu198x-machine-tatung-einstein) and the
[runtime](https://docs.rs/emu198x-runtime-tatung-einstein).

## How it is checked

Each row is a group of tests in the crates'
[`tests/`](https://github.com/emu198x/tatung-einstein/tree/main/crates)
directories or in `src/`. The manufacturer's ROM is copyrighted, so tests that
need it are marked `#[ignore]` and do not run in CI. "MAME" means behaviour or
tables taken from MAME, which is an implementation, not a measurement of
hardware.

| Area | Checked against |
|---|---|
| Z80 speed | A `NOP` costing four T-states. The test names no source for the figure. Board. |
| Start-up with no manufacturer ROM | A guest ROM written for this project. It shows the machine runs code and draws a frame; it does not show the real firmware boots. Board. |
| MOS boot to its prompt | The real X-TAL MOS ROM, which the test expects on the local machine. It checks for text over the backdrop. Ignored by default. Board. |
| Keyboard | The real MOS ROM: the test types a word and reads it off the VDP screen. Ignored by default. Board. For the runtime's key table, a source comment says each cell was probed against the real MOS and the non-printing keys cross-checked against MAME's `tatung/einstein.cpp`. |
| Disk boot | The real MOS and a real CPCEMU `.dsk` from the TOSEC and MAME `einstein_flop` sets. Ctrl-BREAK starts the load. Ignored by default. Board. The runtime has a test for the same keyboard route; it also needs the real MOS and is ignored by default. |
| DSK reading | Synthetic DSK images, including malformed ones, which must fail before replacing a mounted disk. The tests name no outside source. Board and runtime. |
| Analogue joystick reads | The crate's own expectations. The source says the decode is adapted from MAME's `adc0844` device. Board. |
| Snapshots and firmware catalogue | A run-snapshot-restore round trip on a blank machine, and the profile catalogue. These check the crate's own behaviour. Runtime. |

The service manual is the source the machine's comments cite for the memory
and I/O map. No test here compares the crates with a recording from a real
Einstein.

## Known accuracy bugs

Every Emu198x chip shares one issue tracker, in the
[emulator's repository](https://github.com/emu198x/emu198x/issues?q=is%3Aissue%20is%3Aopen%20label%3Achip%3Atatung-einstein),
where this repository's issues carry the `chip:tatung-einstein` label. This
list was last checked against it on 10 December 2026.

- **No interrupt priority.** Only the keyboard raises an interrupt. The
  service manual gives a priority chain: keyboard, CTC, ADC, PIO, then the
  fire button. The crate does not arbitrate between them.
  ([emu198x#2540](https://github.com/emu198x/emu198x/issues/2540))
- **The keyboard vector is unverified.** The crate supplies `$F7`. It has not
  been checked against the keyboard encoder wiring or a hardware trace.
  ([emu198x#2540](https://github.com/emu198x/emu198x/issues/2540))
- **The ADC converts instantly.** The real conversion takes 40 microseconds
  and raises a completion interrupt. The crate does neither.
  ([emu198x#2540](https://github.com/emu198x/emu198x/issues/2540))

## Uncertainties

These are places where I don't know that the crates are right.

- **Port `$24` reads.** The crate toggles the ROM on a read of `$24` as well
  as a write. The service manual describes the latch as responding to an
  output port being addressed, so a read may not toggle it. The source calls
  the behaviour inherited and unverified.
  ([emu198x#2540](https://github.com/emu198x/emu198x/issues/2540))
- **Other control signals.** The drive-select `MON` signal and the PSG
  soft-reset signal's effect on the FDC reset are not qualified.
  ([emu198x#2540](https://github.com/emu198x/emu198x/issues/2540))
- **WD1770 timing and fidelity.** Sector and track writes exist. Raw-MFM and
  LOST DATA behaviour has no separate evidence, and I do not claim that every
  register and command timing is faithful.
  ([emu198x#276](https://github.com/emu198x/emu198x/issues/276))
- **WD1770 reset.** The machine calls the WD1770 crate's `reset`, which runs a
  Restore. The crate has a second answer to whether a Restore runs when the
  master reset line rises, and neither has been checked against the primary
  datasheet scan.
  ([emu198x#2105](https://github.com/emu198x/emu198x/issues/2105))

## Not modelled

- **The Z80 CTC.** Port `$28` is a single read/write register. There are no
  counters, prescalers or interrupts.
  ([emu198x#271](https://github.com/emu198x/emu198x/issues/271))
- **Cassette.** The cassette load port is not wired.
  ([emu198x#275](https://github.com/emu198x/emu198x/issues/275))
- **Printer and serial.** No Intel 8251 USART is wired, so there is no printer
  or RS-232 path.
  ([emu198x#275](https://github.com/emu198x/emu198x/issues/275))
- **A second floppy drive.** The controller supports more drives, but only one
  can be mounted.
  ([emu198x#275](https://github.com/emu198x/emu198x/issues/275))
- **Saving a modified disk.** Exporting a changed DSK to a new file is not
  done.
  ([emu198x#276](https://github.com/emu198x/emu198x/issues/276))
- **Five more decoded blocks.** The source records these as not implemented:
  the serial interface (`$10-$17`), the ADC-interrupt mask (`$21`), ALPH
  (`$22`), the fire-button-interrupt mask (`$25`) and the PIO (`$30-$37`).
- **Unusual DSK layouts.** The reader rejects duplicate sector IDs, mixed
  sector sizes, variable stored lengths, mismatched address marks, recorded
  sector status, non-consecutive IDs and non-uniform track geometry.

## Reporting a difference from real hardware

Open an issue on
[emu198x/emu198x](https://github.com/emu198x/emu198x/issues/new/choose),
whether you use these crates on their own or inside the emulator. This
repository takes pull requests but not issues, so that every report is in
one place and nobody has to know which part is at fault before filing.

The most useful reports name the Einstein model and MOS version, include the
program or register sequence, and say what real hardware does and how you
know: a manual page, a recording, or a test from a suite.

## Contributing

See the [contributing guide](https://github.com/emu198x/.github/blob/main/CONTRIBUTING.md).
A fix should cite the hardware source it follows and come with a test that
fails without it.

## Releases and licence

Each crate is versioned on its own and bumps only when it changes; see the
changelog in each crate's directory, for example the
[board's](https://github.com/emu198x/tatung-einstein/blob/main/crates/emu198x-machine-tatung-einstein/CHANGELOG.md).
Releases go through release-plz: merging its release pull request tags the
crates and publishes them.

Licensed GPL-2.0-or-later.
