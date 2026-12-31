//! Tatung Einstein TC-01 BIOS boot smoke.

use std::env;
use std::fs;
use std::path::PathBuf;

use emu198x_machine_tatung_einstein::Einstein;
use emu198x_zilog_z80::Z80Stepper;

fn bios_path() -> Option<PathBuf> {
    if let Ok(p) = env::var("EMU198X_EINSTEIN_BIOS") {
        let p = PathBuf::from(p);
        if p.exists() {
            return Some(p);
        }
    }
    let home = env::var("HOME").ok()?;
    let p = PathBuf::from(home).join(".emu198x/roms/tatung-einstein/einstein.rom");
    p.exists().then_some(p)
}

#[test]
#[ignore = "FIXTURE: needs Tatung Einstein X-TAL MOS ROM (8 KB) — run with --ignored"]
fn bios_boots_to_mos_prompt() {
    let Some(path) = bios_path() else {
        panic!(
            "Einstein BIOS not found — set EMU198X_EINSTEIN_BIOS or place einstein.rom \
             at ~/.emu198x/roms/tatung-einstein/"
        );
    };
    let bios = fs::read(&path).expect("read BIOS");
    assert_eq!(bios.len(), 0x2000, "BIOS must be exactly 8 KB");

    let mut sys = Einstein::new(bios);
    for _ in 0..300 {
        sys.run_frame();
    }

    // The MOS now boots all the way to its prompt — banner and `Ready`
    // text on the backdrop — instead of hanging at VDP init. That path
    // needed the $24 ROM-toggle, the WD1770 (so disk commands complete),
    // and a synthesised INDEX pulse. The booted screen is a dominant
    // backdrop colour with a few thousand pixels of text; the old hung
    // state was a single uniform colour.
    let fb = sys.framebuffer();
    assert!(!fb.is_empty(), "framebuffer should be allocated");
    let mut counts = std::collections::HashMap::new();
    for &px in fb {
        *counts.entry(px).or_insert(0usize) += 1;
    }
    assert!(
        counts.len() >= 2,
        "expected text over the backdrop; got {} colour(s) (bios: {})",
        counts.len(),
        path.display()
    );
    let backdrop = *counts.values().max().expect("non-empty framebuffer");
    let text = fb.len() - backdrop;
    assert!(
        text >= 500,
        "expected the MOS banner / prompt text; got {text} foreground pixels"
    );
}

/// The MOS keeps its clock with CTC channel 3, through the first page of its
/// vector table. Channel 2 divides 4 MHz by 256 and 125, and channel 3 by 125
/// again, which is once a second.
#[test]
#[ignore = "FIXTURE: needs Tatung Einstein X-TAL MOS ROM (8 KB) — run with --ignored"]
fn the_mos_clock_interrupts_once_a_second() {
    let path = bios_path().expect("Einstein BIOS not found — set EMU198X_EINSTEIN_BIOS");
    let mut sys = Einstein::new(fs::read(&path).expect("read BIOS"));
    for _ in 0..100 {
        sys.run_frame();
    }
    let handler = u16::from_le_bytes([sys.peek(0xFB06), sys.peek(0xFB07)]);
    let mut ticks = Vec::new();
    while ticks.len() < 4 {
        sys.step_tick();
        assert!(sys.frame_count() < 600, "the clock has stopped");
        if sys.cpu().regs.pc == handler
            && ticks
                .last()
                .is_none_or(|&last| sys.cpu_tstates() > last + 1000)
        {
            ticks.push(sys.cpu_tstates());
        }
    }
    for pair in ticks.windows(2) {
        // Give or take the instruction the MOS was in.
        assert!((pair[1] - pair[0]).abs_diff(4_000_000) < 100, "{ticks:?}");
    }
}
