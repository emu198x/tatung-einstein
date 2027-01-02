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
- **Keyboard:** an 8 by 8 matrix hung off the AY's I/O ports.
- **Timers:** a Z80 CTC at ports `$28-$2F`. The MOS keeps its clock with it,
  and games time their music with it.
- **Printer port:** a Z80 PIO at ports `$30-$37`, with its strobe, `BUSY` and
  acknowledge lines. You can plug in a printer that keeps every byte sent to it.
- **Serial port:** an Intel 8251A at ports `$10-$17`, sending and receiving bit
  by bit at the rates CTC channels 0 and 1 set. You can plug in a cable, read
  what comes out and send bytes back. With no cable the chip sends nothing, as
  its `CTS` line is not asserted.
- **Interrupts:** a priority chain of the keyboard, the CTC, the ADC, the PIO
  and the fire buttons.
- **Floppy:** a WD1770 at ports `$18-$1B` with drive select at `$23`, and a
  CPCEMU DSK reader. A disk whose tracks are not a plain grid keeps each
  track's own sectors, with the IDs, deleted-data marks and CRC errors recorded
  on them. A disk can be exported as a new DSK, with what the machine wrote to
  it. A one-sided disk ignores the side line, as the built-in drive's one
  head does.
- **Drives:** all four the controller selects, each with its own head position.
  The TC-01 came with drive 0 and had room for drive 1. Drives 2 and 3 were
  external. An empty drive is the same as one that isn't there.
- **Analogue joysticks:** an ADC0844 at port `$38`, which takes 40
  microseconds over each conversion.

`emu198x-runtime-tatung-einstein` bridges the board to the Emu198x shell and
saves and restores the live machine.

The TC-01 has no cassette interface, so there is none here. Tatung's *Einstein
Hardware Manual* lists every socket on the machine and none is for tape, and the
user handbook, *An Introduction to the Tatung Einstein*, says it "uses disc
storage only". The later Einstein 256 did have a cassette input.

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
| Disk export | Synthetic DSK images with odd IDs, mixed sizes, CRC errors and deleted-data marks, which must come out as they went in. With the real MOS, XtalDOS and Xtal BASIC: a saved program loads from the export in another machine, and a disk `BACKUP` formatted starts one. Those two are ignored by default. Board and runtime. |
| More than one drive | Synthetic disks in all four drives, each written, protected, exported, saved and ejected on its own. With the real MOS and XtalDOS, `COPY` takes a file from drive 0 to each of the others, `BACKUP` copies a disk to drive 1, and the copies work in another machine. The MOS also reads the right track when it comes back to a drive without a seek. Those are ignored by default. Board and runtime. |
| Analogue joystick reads | The crate's own expectations. The source says the decode is adapted from MAME's `adc0844` device. Board. |
| CTC wiring | The rates the service manual gives for the MOS's settings of channels 0 to 2. With the real MOS, an ignored test sees its clock interrupt once a second. Board. |
| Serial port | The framing and status bits in Intel's 8251A data sheet, every asynchronous format at every clock rate, and the 11 bit times of a character at the MOS's settings. With the real MOS, Xtal BASIC and XtalDOS: `PRINT#2` and `INPUT#2`, and `COPY` to `SRL:`. Those are ignored by default. Board and runtime. |
| Printer port | The modes, handshake and interrupts in Zilog's PIO manual. With the real MOS, Xtal BASIC and XtalDOS: `PRINT#1`, a listing, and `COPY` to `LST:`. Those are ignored by default. Board and runtime. |
| Interrupts | A guest program written for this project, checked against the order and masks in the service manual, and the vectors its circuit diagram gives. Board. |
| Older saves | Saves made by the 0.49.2, 0.49.5 and 0.49.6 crates. Runtime. |
| Snapshots and firmware catalogue | A run-snapshot-restore round trip on a blank machine, and the profile catalogue. These check the crate's own behaviour. Runtime. |

The service manual is the source the machine's comments cite for the memory
and I/O map. No test here compares the crates with a recording from a real
Einstein.

## Known accuracy bugs

Every Emu198x chip shares one issue tracker, in the
[emulator's repository](https://github.com/emu198x/emu198x/issues?q=is%3Aissue%20is%3Aopen%20label%3Achip%3Atatung-einstein),
where this repository's issues carry the `chip:tatung-einstein` label. This
list was last checked against it on 2 January 2027.

- **The keyboard is sampled once a frame.** A held key asks for an interrupt
  50 times a second. On the board it asks again as soon as software clears the
  last request, and whether it does depends on which rows the AY is selecting.
  ([emu198x#2540](https://github.com/emu198x/emu198x/issues/2540))

## Uncertainties

These are places where I don't know that the crates are right.

- **The interrupt vectors.** The keyboard, ADC and fire button supply `$08`,
  `$0A` and `$0C`. I read those from the encoder on the service manual's
  circuit diagram, and the layout of the MOS's vector table agrees. MAME uses
  `$F7`, `$FB` and `$FD`. I have not found a program that settles it by taking
  one of these interrupts, or a hardware trace.
  ([emu198x#2540](https://github.com/emu198x/emu198x/issues/2540))
- **The rate of the MOS's clock.** The MOS 1.2 ROM sets the CTC to interrupt
  once a second. The service manual's description says every two seconds. The
  crate follows the ROM.
- **The printer's speed.** Tatung's manual does not give one. The printer here is
  busy for 200 microseconds with each byte, which is the 5 KB a second of a
  Commodore MPS 1230.
- **The PIO when its mode is set.** Zilog's manual says only a data write raises
  `ARDY` in output mode. MAME also raises it as the mode is set, which would
  strobe the printer once at power-on. The crate follows the manual.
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

- **The user port.** PIO port B works, but nothing can be plugged into it, so
  its inputs read high.
- **Parts of the 8251 and the PIO that the Einstein can't reach.** The 8251 has
  no synchronous mode: its socket carries no clock. The PIO has no mode 2.
- **Sector order on a plain disk.** A disk that is a plain grid is kept in
  order of sector ID. An export has that order, not the one in the image that
  was loaded. A track the image left out is exported full of zeros, which is how
  it reads. Formatting such a disk with another layout has no effect.
- **The ALPHA LOCK light**, at port `$22`.
- **Some DSK layouts.** The reader refuses sectors over 1,024 bytes, sectors
  whose stored length is not the one their ID gives, and sectors recorded with a
  status other than a CRC error or a deleted-data mark.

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
