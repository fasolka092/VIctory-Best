//! A host pad's presses keep the host display and system awake.
//!
//! Windows counts keyboard and mouse input as activity, but not a pad's
//! (XInput, SDL or a PlayStation pad over HID): a player on a pad alone had
//! the display turned off by the power plan's timeout in the middle of play
//! (the title kept drawing at its rate; Alt+Tab brought the picture back).
//! A pad pressed now resets the system's idle timers, as input does on the
//! console; a pad left alone still lets the display time out, and title
//! deferrals (`display`) keep it on through what plays with no input.

use std::sync::atomic::{AtomicU64, Ordering};

/// The least time between two resets, in gameinput's microseconds: the
/// shortest display timeout Windows offers is a minute.
const EVERY_US: u64 = 10_000_000;

/// When the idle timers were last reset (gameinput's clock; 0 never).
static LAST: AtomicU64 = AtomicU64::new(0);

/// A host pad was pressed at `now` (gameinput's clock, microseconds).
pub(super) fn pad_pressed(now: u64) {
    if let Some(first) = due(&LAST, now) {
        reset_idle();
        if first {
            tracing::info!("display: a pad's presses keep the display and system awake (as other input does)");
        }
    }
}

/// Whether a reset is due at `now`, and if so whether it is the first:
/// claims it, so that only one of several callers resets.
fn due(last: &AtomicU64, now: u64) -> Option<bool> {
    let was = last.load(Ordering::Relaxed);
    if was != 0 && now.saturating_sub(was) < EVERY_US {
        return None;
    }
    // `now` can be 0 at the clock's start; 0 means "never".
    last.compare_exchange(was, now.max(1), Ordering::Relaxed, Ordering::Relaxed)
        .ok()
        .map(|_| was == 0)
}

#[cfg(windows)]
fn reset_idle() {
    use windows_sys::Win32::System::Power::{ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
    // SAFETY: no pointers. Without ES_CONTINUOUS the call only resets the
    // display and sleep idle timers; it holds nothing on.
    unsafe { SetThreadExecutionState(ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED) };
}

#[cfg(not(windows))]
fn reset_idle() {}

#[cfg(test)]
mod tests {
    use super::{EVERY_US, due};
    use std::sync::atomic::AtomicU64;

    #[test]
    fn the_first_press_resets_then_at_most_once_every_ten_seconds() {
        let last = AtomicU64::new(0);
        // The clock's very start counts as a time like any other.
        assert_eq!(due(&last, 0), Some(true));
        assert_eq!(due(&last, 5), None);
        assert_eq!(due(&last, EVERY_US - 1), None);
        assert_eq!(due(&last, EVERY_US + 1), Some(false));
        assert_eq!(due(&last, EVERY_US + 2), None);
        assert_eq!(due(&last, 3 * EVERY_US), Some(false));
    }
}
