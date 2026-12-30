// What happens to a notch of the mouse wheel: how far it scrolls, which
// way, and the short animation that smooths it.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use crate::config::{Config, Direction};
use crate::sys::{self, Wheel};

const FRAME: Duration = Duration::from_millis(8);
/// Seconds in which the distance left shrinks to 37%. Tuned by feel.
const TAU: f64 = 0.030;

/// Signed pixels to scroll instead of what macOS would do, or None to
/// leave the event alone.
pub fn distance(wheel: &Wheel, config: &Config) -> Option<i32> {
    // With a modifier held, macOS and applications give the wheel other
    // meanings, such as zoom.
    if wheel.modifier || wheel.horizontal {
        return None;
    }
    // A slow notch may be less than a line; the pixels still have a sign.
    let sign = match wheel.lines.signum() {
        0 => wheel.pixels.signum(),
        sign => sign,
    };
    if sign == 0 {
        return None;
    }
    let pixels = match config.scroll_pixels {
        Some(n) => i64::from(n),
        None => wheel.pixels.saturating_abs().max(1),
    };
    let flip = match config.scroll_direction {
        Some(Direction::Natural) => !wheel.natural,
        Some(Direction::Traditional) => wheel.natural,
        None => false,
    };
    let signed = if flip { -sign * pixels } else { sign * pixels };
    i32::try_from(signed).ok()
}

/// A distance played out over time: fast at first, then easing out.
#[derive(Default)]
struct Animation {
    /// Where the curve is, as pixels before the end.
    left: f64,
    /// The same in whole pixels: what has not been handed out yet. Kept
    /// apart so that rounding never loses a pixel of a notch.
    unsent: f64,
}

impl Animation {
    /// Add a notch. Returns whether it starts a new motion.
    fn add(&mut self, distance: i32) -> bool {
        let distance = f64::from(distance);
        // Turning the wheel back stops the old motion at once.
        if self.left * distance < 0.0 {
            *self = Animation::default();
        }
        let starts = self.finished();
        self.left += distance;
        self.unsent += distance;
        starts
    }

    /// Advance by `dt` and return the pixels to scroll now.
    fn step(&mut self, dt: Duration) -> i32 {
        let mut left = self.left * (-dt.as_secs_f64() / TAU).exp();
        if self.left.abs() < 1.0 || left.abs() < 0.5 {
            left = 0.0;
        }
        let unsent = left.abs().ceil().copysign(left);
        let pixels = self.unsent - unsent;
        self.left = left;
        self.unsent = unsent;
        pixels as i32
    }

    fn finished(&self) -> bool {
        self.left == 0.0
    }
}

/// Scroll smoothly by each distance received. Returns when the sender is
/// gone; run it in a thread of its own.
pub fn animate(notches: &Receiver<i32>) {
    let mut animation = Animation::default();
    let mut last = Instant::now();
    loop {
        let notch = if animation.finished() {
            notches.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            notches.recv_timeout(FRAME)
        };
        let now = Instant::now();
        let mut dt = now - last;
        last = now;
        match notch {
            Ok(distance) => {
                if animation.add(distance) {
                    // The first step goes out at once, without lag.
                    dt = FRAME;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let pixels = animation.step(dt);
        if pixels != 0 {
            sys::post_scroll(pixels);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play_out(animation: &mut Animation) -> i32 {
        let mut total = 0;
        for _ in 0..200 {
            total += animation.step(Duration::from_micros(8300));
        }
        assert!(animation.finished());
        total
    }

    // Rounding each frame must not lose or add pixels, also when notches
    // arrive in the middle of a frame.
    #[test]
    fn notches_add_up() {
        for distance in [1, 7, 100, -100, 333, 1000] {
            let mut animation = Animation::default();
            let mut total = 0;
            for i in 0..50 {
                animation.add(distance);
                total += animation.step(Duration::from_micros(700 * i));
            }
            total += play_out(&mut animation);
            assert_eq!(total, 50 * distance);
        }
    }

    #[test]
    fn turning_back_cancels_the_rest() {
        let mut animation = Animation::default();
        animation.add(100);
        assert!(animation.step(FRAME) > 0);
        animation.add(-100);
        assert_eq!(play_out(&mut animation), -100);
    }

    // The setting names a direction; whether that means a flip depends on
    // what macOS has already done to the event.
    #[test]
    fn direction_accounts_for_the_system_setting() {
        let cases = [
            (None, false, 100),
            (None, true, 100),
            (Some(Direction::Natural), false, -100),
            (Some(Direction::Natural), true, 100),
            (Some(Direction::Traditional), false, 100),
            (Some(Direction::Traditional), true, -100),
        ];
        for (scroll_direction, natural, expected) in cases {
            let config = Config {
                scroll_direction,
                scroll_pixels: Some(100),
                ..Config::default()
            };
            let wheel = Wheel {
                lines: 3,
                pixels: 30,
                horizontal: false,
                modifier: false,
                natural,
            };
            assert_eq!(distance(&wheel, &config), Some(expected));
        }
    }
}
