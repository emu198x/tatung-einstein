//! The interrupt chain, driven by a program running on the machine.
//!
//! Priority, masks and the vector encoder: Tatung EINSTEIN TC01 Service Manual,
//! §3.2.8 and circuit diagram.

use emu198x_machine_tatung_einstein::Einstein;

const KEYBOARD: u8 = 1;
const CTC: u8 = 2;
const ADC: u8 = 3;
const FIRE: u8 = 4;

/// A program that sets up with `code`, then waits with interrupts on. Each
/// handler adds its device's number to a list at $9000 and does `finish`.
fn machine(code: &[u8], finish: [&[u8]; 4]) -> Einstein {
    let mut rom = vec![0; 0x2000];
    // LD SP,$F000 : LD A,$01 : LD I,A : IM 2 : LD IX,$9000
    let start = [
        0x31, 0x00, 0xF0, 0x3E, 0x01, 0xED, 0x47, 0xED, 0x5E, 0xDD, 0x21, 0x00, 0x90,
    ];
    rom[..start.len()].copy_from_slice(&start);
    let end = start.len() + code.len();
    rom[start.len()..end].copy_from_slice(code);
    rom[end..end + 3].copy_from_slice(&[0xFB, 0x18, 0xFE]); // EI : JR $
    for (index, vector) in [0x08_usize, 0x06, 0x0A, 0x0C].into_iter().enumerate() {
        let handler = 0x200 + 0x40 * index;
        rom[0x100 + vector..0x102 + vector].copy_from_slice(&(handler as u16).to_le_bytes());
        // LD (IX+0),device : INC IX
        let mut body = vec![0xDD, 0x36, 0x00, index as u8 + 1, 0xDD, 0x23];
        body.extend(finish[index]);
        body.extend([0xFB, 0xED, 0x4D]); // EI : RETI
        rom[handler..handler + body.len()].copy_from_slice(&body);
    }
    Einstein::new(rom)
}

/// IN A,($20)
const CLEAR_KEYBOARD: &[u8] = &[0xDB, 0x20];
/// LD A,$03 : OUT ($2B),A, which stops channel 3
const STOP_CTC: &[u8] = &[0x3E, 0x03, 0xD3, 0x2B];
/// IN A,($38)
const CLEAR_ADC: &[u8] = &[0xDB, 0x38];
/// LD A,$01 : OUT ($25),A
const MASK_FIRE: &[u8] = &[0x3E, 0x01, 0xD3, 0x25];

const CLEAR_EACH: [&[u8]; 4] = [CLEAR_KEYBOARD, STOP_CTC, CLEAR_ADC, MASK_FIRE];

fn out(port: u8, value: u8) -> [u8; 4] {
    [0x3E, value, 0xD3, port]
}

/// LD B,0 : DJNZ $, over 800 µs: long enough for every device to ask.
const WAIT: [u8; 4] = [0x06, 0x00, 0x10, 0xFE];

/// The handlers that ran, in order.
fn handled(machine: &Einstein) -> Vec<u8> {
    (0x9000..)
        .map(|address| machine.peek(address))
        .take_while(|&device| device != 0)
        .collect()
}

/// Every device asking at once, with the interrupts in `masked` left masked.
fn all_at_once(masked: &[u8]) -> Einstein {
    let mask = |device| u8::from(masked.contains(&device));
    let code = [
        out(0x20, mask(KEYBOARD)),
        out(0x21, mask(ADC)),
        out(0x25, mask(FIRE)),
        out(0x28, 0x00), // CTC vector base
        out(0x2B, 0x07 | (1 - mask(CTC)) << 7),
        out(0x2B, 0x01), // Channel 3: a zero every 16 clocks
        out(0x38, 0x04), // Start a conversion
        WAIT,
    ]
    .concat();
    let mut machine = machine(&code, CLEAR_EACH);
    machine.press_key(2, 5);
    machine.set_fire_button(2, true);
    machine.run_frame();
    machine
}

#[test]
fn devices_interrupt_in_the_service_manual_s_order() {
    assert_eq!(handled(&all_at_once(&[])), [KEYBOARD, CTC, ADC, FIRE]);
}

#[test]
fn each_mask_silences_its_own_device() {
    for masked in [KEYBOARD, CTC, ADC, FIRE] {
        let expected: Vec<u8> = (1..=4).filter(|&device| device != masked).collect();
        assert_eq!(handled(&all_at_once(&[masked])), expected);
    }
}

/// `/RESET` presets the mask latches, so nothing interrupts until asked to.
#[test]
fn interrupts_start_masked() {
    let mut machine = machine(&out(0x38, 0x04), CLEAR_EACH);
    machine.press_key(2, 5);
    machine.set_fire_button(1, true);
    for _ in 0..3 {
        machine.run_frame();
    }
    assert_eq!(handled(&machine), []);
}

/// The mask gates the keyboard's request; it does not clear the latch.
#[test]
fn a_masked_key_interrupts_once_unmasked() {
    let code = [out(0x20, 0x01), WAIT, out(0x20, 0x00), WAIT].concat();
    let mut machine = machine(&code, CLEAR_EACH);
    machine.press_key(2, 5);
    machine.run_frame();
    assert_eq!(handled(&machine), [KEYBOARD]);
}

/// The ADC waits while the CTC's handler runs, even with interrupts back on:
/// only `RETI` lifts the CTC's `IEO`.
#[test]
fn a_ctc_handler_holds_off_the_devices_below_it_until_reti() {
    let code = [
        out(0x21, 0x00),
        out(0x28, 0x00),
        out(0x2B, 0x87),
        out(0x2B, 0x01),
        out(0x38, 0x04),
        WAIT,
    ]
    .concat();
    // Stop the channel, allow interrupts, wait, then note that the wait is over.
    let slow = [STOP_CTC, &[0xFB], &WAIT, &[0xDD, 0x36, 0x00, 9, 0xDD, 0x23]].concat();
    let mut machine = machine(&code, [CLEAR_KEYBOARD, &slow, CLEAR_ADC, MASK_FIRE]);
    machine.run_frame();
    assert_eq!(handled(&machine), [CTC, 9, ADC]);
}
