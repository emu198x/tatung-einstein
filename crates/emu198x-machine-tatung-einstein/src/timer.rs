//! The Z80 CTC (I058) and the clocks the board gives it.
//!
//! From the service manual's circuit diagram and its §3.2.9. MAME's `tatung/einstein.cpp` wires the chip the same way.
//!
//! | Channel | `CLK/TRG` | `ZC/TO` |
//! |---|---|---|
//! | 0 | 2 MHz | serial transmit clock |
//! | 1 | 2 MHz | serial receive clock |
//! | 2 | 2 MHz | channel 3's `CLK/TRG` |
//! | 3 | channel 2's `ZC/TO` | no pin |
//!
//! The chip's own clock is the 4 MHz system clock. The serial chip is not
//! modelled, so the outputs of channels 0 and 1 go nowhere.

use emu198x_zilog_z80_ctc::{Ctc, NUM_CHANNELS};
use serde::{Deserialize, Serialize};

/// System clocks between active edges of the 2 MHz clock.
const EDGE_CLOCKS: u32 = 2;

/// What the board needs to know of a channel that the chip does not report.
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
struct Channel {
    /// The last time constant written; 0 means 256.
    time_constant: u8,
    /// Whether the next byte written is a time constant.
    constant_follows: bool,
    /// Whether the timer divides by 256 rather than 16.
    divides_by_256: bool,
    /// Acknowledged, and not yet released by `RETI`.
    in_service: bool,
}

impl Channel {
    /// Counts between zeros.
    fn counts(self) -> u32 {
        match self.time_constant {
            0 => 256,
            constant => u32::from(constant),
        }
    }

    fn timer_divisor(self) -> u32 {
        if self.divides_by_256 { 256 } else { 16 }
    }
}

/// The CTC with its inputs wired as the Einstein wires them.
///
/// Software polls ports far more often than the CTC does anything, so clocks
/// that nothing could notice are owed to the chip until something looks at it.
/// [`Self::settle`] pays them, and has to be called before a save.
#[derive(Serialize, Deserialize)]
pub(crate) struct CounterTimer {
    chip: Ctc,
    channels: [Channel; NUM_CHANNELS],
    /// The 2 MHz clock's level.
    clock_high: bool,
    /// Clocks that have passed and the chip has not had. They bring no request.
    #[serde(skip)]
    owed: u32,
    /// Clocks sure to bring no request, counted from the last one the chip had.
    #[serde(skip)]
    quiet: u32,
    /// Clocks until channel 2 next reaches zero, once it has been seen to.
    #[serde(skip)]
    channel_2_ends_in: Option<u32>,
}

impl CounterTimer {
    /// The chip as `/RESET` leaves it.
    pub(crate) fn new() -> Self {
        Self {
            chip: Ctc::new(),
            channels: [Channel::default(); NUM_CHANNELS],
            clock_high: false,
            owed: 0,
            quiet: 0,
            channel_2_ends_in: None,
        }
    }

    pub(crate) fn chip(&self) -> &Ctc {
        &self.chip
    }

    /// Let `clocks` pass.
    pub(crate) fn pass(&mut self, clocks: u32) {
        self.owed += clocks;
        if self.owed > self.quiet {
            self.settle();
        }
    }

    /// Give the chip the clocks it is owed.
    pub(crate) fn settle(&mut self) {
        let owed = std::mem::take(&mut self.owed);
        self.run(owed);
        self.quiet = self.clocks_before_a_request();
    }

    /// Clocks sure to pass without a new interrupt request.
    pub(crate) fn quiet_clocks(&self) -> u32 {
        self.quiet - self.owed
    }

    pub(crate) fn read(&mut self, channel: u8) -> u8 {
        self.settle();
        self.chip.read(channel)
    }

    pub(crate) fn write(&mut self, channel: u8, value: u8) {
        self.settle();
        let state = &mut self.channels[usize::from(channel & 3)];
        if state.constant_follows {
            state.time_constant = value;
            state.constant_follows = false;
        } else if value & 0x01 != 0 {
            state.divides_by_256 = value & 0x20 != 0;
            state.constant_follows = value & 0x04 != 0;
        }
        self.chip.write(channel, value);
        if channel & 3 == 2 {
            self.channel_2_ends_in = None;
        }
        self.quiet = self.clocks_before_a_request();
    }

    /// One 4 MHz clock.
    fn tick(&mut self) {
        self.clock_high = !self.clock_high;
        for channel in 0..3 {
            self.chip.set_trg(channel, self.clock_high);
        }
        self.chip.set_trg(3, self.chip.zc_to(2));
        self.chip.tick();
        self.channel_2_ends_in = if self.chip.zc_to(2) {
            Some(self.channel_2_period())
        } else {
            self.channel_2_ends_in.map(|clocks| clocks - 1)
        };
    }

    /// The same as `clocks` calls to [`Self::tick`].
    fn run(&mut self, mut clocks: u32) {
        while clocks != 0 {
            let quiet = clocks.min(self.clocks_before_channel_2_ends());
            let Some(turns) = self.free_running_turns(quiet) else {
                self.tick();
                clocks -= 1;
                continue;
            };
            // Whole turns of every counter leave them as they were.
            self.chip.run(turns);
            self.channel_2_ends_in = self.channel_2_ends_in.map(|left| left - turns);
            clocks -= turns;
            for _ in 0..(quiet - turns).clamp(1, clocks) {
                self.tick();
                clocks -= 1;
            }
        }
    }

    /// How many of `clocks` can pass with the 2 MHz clock held, and leave the
    /// chip as if it had not been: fewer than `clocks`, unless both are 0. `None`
    /// if an edge is about to change something.
    fn free_running_turns(&self, clocks: u32) -> Option<u32> {
        // Channel 2 counting the clock reaches channel 3, whose input here is
        // at rest only between channel 2's pulses.
        if self.chip.quiet_edges(2).is_some() || self.channel_3_edge_is_due() {
            return None;
        }
        let mut turn = EDGE_CLOCKS;
        // An interrupting channel must be seen to reach zero.
        let mut keep = 1;
        for channel in 0..2 {
            if let Some(edges) = self.chip.quiet_edges(channel) {
                if !self.chip.counter_mode(channel) {
                    return None; // The next edge starts a timer.
                }
                turn = lcm(
                    turn,
                    EDGE_CLOCKS * self.channels[usize::from(channel)].counts(),
                );
                if edges != u32::MAX {
                    keep = turn;
                }
            }
        }
        let spare = clocks.saturating_sub(keep);
        Some(spare - spare % turn)
    }

    /// Whether a pulse from channel 2 is on its way into channel 3.
    fn channel_3_edge_is_due(&self) -> bool {
        self.chip.zc_to(2) || self.chip.sampled_trg(3)
    }

    /// Clocks sure to pass before channel 2 next reaches zero.
    fn clocks_before_channel_2_ends(&self) -> u32 {
        if let Some(clocks) = self.channel_2_ends_in {
            clocks - 1
        } else if self.chip.running(2) {
            u32::from(self.chip.counter(2) - 1) * self.channel_2_count_clocks()
        } else {
            u32::MAX
        }
    }

    /// Clocks between channel 2's zeros.
    fn channel_2_period(&self) -> u32 {
        self.channels[2].counts() * self.channel_2_count_clocks()
    }

    /// Clocks channel 2 takes over each count.
    fn channel_2_count_clocks(&self) -> u32 {
        if self.chip.counter_mode(2) {
            EDGE_CLOCKS
        } else {
            self.channels[2].timer_divisor()
        }
    }

    /// Clocks from now sure to pass without a new interrupt request.
    fn clocks_before_a_request(&self) -> u32 {
        let mut quiet = self.chip.quiet_clocks();
        for channel in 0..3 {
            if let Some(edges) = self.chip.quiet_edges(channel) {
                quiet = quiet.min(edges.saturating_mul(EDGE_CLOCKS));
            }
        }
        match self.chip.quiet_edges(3) {
            None | Some(u32::MAX) => quiet,
            Some(edges) => {
                let due = u32::from(self.channel_3_edge_is_due());
                if edges < due {
                    return 0;
                }
                let pulses = (edges - due).saturating_mul(self.channel_2_period());
                quiet.min(self.clocks_before_channel_2_ends().saturating_add(pulses))
            }
        }
    }

    /// Whether the chip would pull `/INT` low, given its `IEI` pin high.
    pub(crate) fn interrupt(&self) -> bool {
        self.chip.interrupt()
    }

    /// The chip's `IEO` pin, given its `IEI` pin high: low from a request until
    /// the `RETI` that ends its handler.
    pub(crate) fn lets_others_interrupt(&self) -> bool {
        !self.interrupt() && !self.channels.iter().any(|channel| channel.in_service)
    }

    /// Accept the chip's interrupt and return its vector.
    pub(crate) fn acknowledge(&mut self) -> u8 {
        self.settle();
        let vector = self.chip.acknowledge();
        // Bits 1 and 2 of the vector are the channel.
        self.channels[usize::from(vector >> 1 & 3)].in_service = true;
        self.quiet = self.clocks_before_a_request();
        vector
    }

    /// The Z80 has fetched a `RETI`.
    pub(crate) fn reti(&mut self) {
        if let Some(channel) = self.channels.iter_mut().find(|channel| channel.in_service) {
            channel.in_service = false;
        }
        self.settle();
        self.chip.reti();
        self.quiet = self.clocks_before_a_request();
    }
}

fn lcm(a: u32, b: u32) -> u32 {
    let (mut x, mut y) = (a, b);
    while y != 0 {
        (x, y) = (y, x % y);
    }
    a / x * b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(timer: &CounterTimer) -> Vec<u8> {
        postcard::to_allocvec(timer).expect("saves")
    }

    /// Program the chip as the X-TAL MOS does at power-on.
    fn as_the_mos_sets_it() -> CounterTimer {
        let mut timer = CounterTimer::new();
        timer.write(0, 0x00);
        for (channel, control, constant) in
            [(2, 0x3F, 125), (3, 0xDF, 125), (0, 0x5D, 13), (1, 0x5D, 13)]
        {
            timer.write(channel, control);
            timer.write(channel, constant);
        }
        timer
    }

    /// The service manual's table of CTC outputs: 153.85 kHz from channels 0
    /// and 1, and 125 Hz from channel 2. Channel 3 then counts 125 of those.
    #[test]
    fn the_mos_settings_give_the_rates_in_the_service_manual() {
        let mut timer = as_the_mos_sets_it();
        let mut pulses = [0; 3];
        let mut interrupt_after = None;
        for clock in 1..=4_100_000 {
            timer.tick();
            for channel in 0..3 {
                pulses[usize::from(channel)] += u32::from(timer.chip().zc_to(channel));
            }
            if timer.interrupt() && interrupt_after.is_none() {
                interrupt_after = Some(clock);
            }
        }
        assert_eq!(pulses, [4_100_000 / 26, 4_100_000 / 26, 128]);
        // A second, give or take the 2 MHz edge the timer starts on.
        let clocks = interrupt_after.expect("channel 3 interrupts");
        assert!((4_000_000..4_000_004).contains(&clocks), "{clocks}");
    }

    #[test]
    fn running_matches_ticking_and_no_interrupt_comes_early() {
        let (mut requests, mut long_runs, mut chained) = (0, 0, 0);
        for seed in 1..=15_u64 {
            let mut state = 0x9E37_79B9 * seed;
            let mut rng = move |n: u64| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state >> 20) % n
            };
            let (mut run, mut ticked) = (as_the_mos_sets_it(), as_the_mos_sets_it());
            for turn in 0..300 {
                if rng(3) == 0 {
                    let channel = rng(4) as u8;
                    let control = rng(256) as u8 | 1;
                    let constant = [1, 2, 13, 26, 125, 0][rng(6) as usize];
                    for timer in [&mut run, &mut ticked] {
                        timer.write(channel, control);
                        if control & 4 != 0 {
                            timer.write(channel, constant);
                        }
                    }
                }
                let quiet = ticked.clocks_before_a_request();
                let most = [4, 300, 60_000][rng(3) as usize];
                let clocks = 1 + rng(most) as u32;
                let before = ticked.interrupt();
                let in_steps = rng(2) == 0;
                for clock in 1..=clocks {
                    ticked.tick();
                    if clock <= quiet {
                        assert_eq!(ticked.interrupt(), before, "seed {seed}, turn {turn}");
                    }
                    if in_steps {
                        run.pass(1);
                        assert_eq!(run.interrupt(), ticked.interrupt(), "seed {seed}");
                    }
                }
                if !in_steps {
                    run.pass(clocks);
                }
                let channel = rng(4) as u8;
                assert_eq!(run.read(channel), ticked.chip.read(channel));
                assert_eq!(saved(&run), saved(&ticked), "seed {seed}, turn {turn}");
                long_runs += u32::from(quiet > 1000);
                if ticked.interrupt() {
                    requests += 1;
                    let vector = ticked.acknowledge();
                    assert_eq!(run.acknowledge(), vector);
                    chained += u32::from(vector == 6);
                    if rng(4) != 0 {
                        run.reti();
                        ticked.reti();
                    }
                }
            }
        }
        assert!(
            requests > 500 && long_runs > 120 && chained > 75,
            "too little: {requests} requests, {long_runs} long runs, {chained} from channel 3"
        );
    }

    #[test]
    fn a_handler_blocks_the_chain_until_its_reti() {
        let mut timer = CounterTimer::new();
        timer.write(1, 0x85); // Timer, interrupt on, constant follows
        timer.write(1, 1);
        assert!(timer.lets_others_interrupt());
        timer.pass(16);
        assert!(timer.interrupt() && !timer.lets_others_interrupt());
        assert_eq!(timer.acknowledge(), 0x02);
        assert!(!timer.interrupt() && !timer.lets_others_interrupt());
        timer.reti();
        assert!(timer.lets_others_interrupt());
    }
}
