//! Waits that end on time: the OS sleep can wake up to a millisecond or
//! so late, which shows as uneven frames at a fixed 30 fps base or a 60 fps
//! frame-generated output. A wait can sleep until a little before its
//! deadline and spin the rest, trading that much CPU for an exact wake.
//!
//! Each place that waits has its own switch, off by default:
//! `LARP_PACE_SPIN_US` (the title's frame clock, `frame.rs`) and
//! `LARP_FG_SPIN_US` (the frame-generation pacer, `dlssfg.rs`). The value is
//! microseconds spun before the deadline, `0` to `4000`; unset, `0`, `off`
//! or anything unreadable leaves the plain sleep.
#![allow(clippy::module_name_repetitions)]

use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// The most a switch may ask to spin: a quarter of a 60 fps frame.
const MOST_SPIN_US: u64 = 4000;

/// Microseconds to spin from a switch's value: trimmed, clamped to
/// [`MOST_SPIN_US`], `0` when unset, `off` or unreadable.
fn spin_from(value: Option<&str>) -> Duration {
    let us = value
        .map(str::trim)
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0)
        .min(MOST_SPIN_US);
    Duration::from_micros(us)
}

fn spin_switch(cell: &OnceLock<Duration>, var: &str, label: &str) -> Duration {
    *cell.get_or_init(|| {
        let spin = spin_from(std::env::var(var).ok().as_deref());
        tracing::info!(spin_us = spin.as_micros() as u64, "pacing: {label} ({var})");
        spin
    })
}

/// How long the title's frame clock spins before each tick (`LARP_PACE_SPIN_US`).
pub(crate) fn pace_spin() -> Duration {
    static SPIN: OnceLock<Duration> = OnceLock::new();
    spin_switch(
        &SPIN,
        "LARP_PACE_SPIN_US",
        "title frame clock spins before each tick",
    )
}

/// How long the frame-generation pacer spins before each due picture (`LARP_FG_SPIN_US`).
pub(crate) fn fg_spin() -> Duration {
    static SPIN: OnceLock<Duration> = OnceLock::new();
    spin_switch(
        &SPIN,
        "LARP_FG_SPIN_US",
        "frame generation pacer spins before each picture",
    )
}

/// How long to sleep before spinning, for a wait of `wait` with `spin`
/// spun at its end: the whole wait when there is no spin.
fn sleep_part(wait: Duration, spin: Duration) -> Duration {
    wait.saturating_sub(spin)
}

/// Spins until `deadline`. Gives the core back while more than a fifth of
/// a millisecond is left (another thread may need it); spins tight after.
pub(crate) fn spin_until(deadline: Instant) {
    loop {
        let now = Instant::now();
        if now >= deadline {
            return;
        }
        if deadline - now > Duration::from_micros(200) {
            std::thread::yield_now();
        } else {
            std::hint::spin_loop();
        }
    }
}

/// Sleeps `wait`, spinning the last `spin` of it so the wait ends on time.
/// With no spin this is `std::thread::sleep`.
pub(crate) fn sleep(wait: Duration, spin: Duration) {
    if spin.is_zero() {
        std::thread::sleep(wait);
        return;
    }
    let deadline = Instant::now() + wait;
    let first = sleep_part(wait, spin);
    if !first.is_zero() {
        std::thread::sleep(first);
    }
    spin_until(deadline);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spin_switch_values_are_read_and_bounded() {
        assert_eq!(spin_from(None), Duration::ZERO);
        assert_eq!(spin_from(Some("off")), Duration::ZERO);
        assert_eq!(spin_from(Some("0")), Duration::ZERO);
        assert_eq!(spin_from(Some(" 1500 ")), Duration::from_micros(1500));
        assert_eq!(
            spin_from(Some("999999")),
            Duration::from_micros(MOST_SPIN_US)
        );
        assert_eq!(spin_from(Some("-5")), Duration::ZERO);
    }

    #[test]
    fn the_sleep_stops_short_by_the_spin() {
        let ms = Duration::from_millis;
        assert_eq!(sleep_part(ms(33), Duration::ZERO), ms(33));
        assert_eq!(sleep_part(ms(33), ms(2)), ms(31));
        assert_eq!(sleep_part(ms(1), ms(2)), Duration::ZERO);
    }

    #[test]
    fn a_spun_wait_never_ends_early() {
        let wait = Duration::from_millis(3);
        let start = Instant::now();
        sleep(wait, Duration::from_millis(2));
        assert!(start.elapsed() >= wait);
        // A deadline already passed returns at once.
        spin_until(start);
    }
}
