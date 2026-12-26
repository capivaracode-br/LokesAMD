//! Lokes: when each picture of a frame's is shown, for [`crate::dlssfg`]'s pacer (`LARP_FG_SPREAD`): at even steps from
//! when the card made them, across the title's next present.
//!
//! Why: the title presents a frame long before the card has drawn it, and the generated pictures are made only after
//! that: some 20 to 30 ms behind the present on an RX 7600 at 4x, of steps of 10 ms. Steps counted from the present
//! (moved by one step less a little at most, so that all were shown before the next present) were over by the time the
//! pictures were made: they reached the screen together, then nothing for the rest of the frame. The log said so: 98 of
//! 116 waits for the first picture ended at the cap, and 95th percentiles of 29 ms between pictures of a 10 ms step.
//!
//! Here a frame's pictures are shown from when they are made, after the ones of the frame before, and the next present
//! of the title's does not end them. It costs latency, the time the pictures were early by before (in a model of that
//! session: 16 ms where they are made 20 ms after the present), and the pictures of the frames in turn: a second set of
//! textures, a third if ever needed.

use std::time::{Duration, Instant};

/// Whether it is on: `LARP_FG_SPREAD` (`asked`), else on an AMD card.
pub(crate) fn wanted(asked: Option<&str>, amd: bool) -> bool {
    match asked.map(str::trim) {
        Some("1" | "on") => true,
        Some("0" | "off") => false,
        _ => amd,
    }
}

/// The steps of one of the title's frames: `each` generated pictures, then its own.
pub(crate) struct Steps {
    /// The title's present, and when the card was seen to have made the pictures.
    pub since: Instant,
    pub made: Option<Instant>,
    each: u32,
    /// The next picture: 0 to `each`, which is the title's own.
    next: u32,
    /// When it is shown, once they have begun, and the time to the one after it.
    due: Option<Instant>,
    step: Duration,
}

impl Steps {
    pub(crate) fn new(since: Instant, each: u32) -> Steps {
        Steps { since, made: None, each, next: 0, due: None, step: Duration::ZERO }
    }

    pub(crate) fn begun(&self) -> bool {
        self.due.is_some()
    }

    /// The first picture's time, once made: when the frame before leaves room (`free`), or `now`. Behind by more than
    /// a step and a half, generated pictures are left out until it is not; behind by less, the steps are a little
    /// shorter. How many are left out.
    pub(crate) fn begin(&mut self, free: Option<Instant>, now: Instant, interval: Duration) -> u32 {
        let step = interval / (self.each + 1);
        let start = free.map_or(now, |f| f.max(now));
        let behind = start.saturating_duration_since(self.made.unwrap_or(now));
        let out = if behind > step.mul_f32(1.5) {
            ((behind.as_secs_f32() / step.as_secs_f32().max(1e-4)) as u32).min(self.each)
        } else {
            0
        };
        self.next = out;
        self.step = if behind > step.mul_f32(0.4) { step.mul_f32(0.92) } else { step };
        self.due = Some(start);
        out
    }

    /// When the next picture is shown.
    pub(crate) fn due(&self) -> Option<Instant> {
        self.due
    }

    /// The picture to show at `now`, if one is due: the newest, but never past the title's own; with how many were
    /// left out for it.
    pub(crate) fn take(&mut self, now: Instant) -> Option<(u32, u32)> {
        let mut due = self.due.filter(|&d| d <= now)?;
        let mut out = 0;
        while self.next < self.each && due + self.step <= now {
            self.next += 1;
            due += self.step;
            out += 1;
        }
        let shown = self.next;
        self.next += 1;
        // Of a picture shown late the one after keeps its time, unless that would be on top of it.
        self.due = Some((due + self.step).max(now + self.step / 2));
        Some((shown, out))
    }

    /// Every picture was shown: `due` is then when the next frame's may begin.
    pub(crate) fn over(&self) -> bool {
        self.next > self.each
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: f32) -> Duration {
        Duration::from_secs_f32(n / 1e3)
    }

    /// The times pictures are shown at, of frames presented every 40 ms and made `late` ms after, looked at each ms.
    fn run(late: &[f32], each: u32) -> (Vec<f32>, u32) {
        let t = Instant::now();
        let (mut shown, mut left_out, mut free) = (Vec::new(), 0, None);
        let mut frames: std::collections::VecDeque<(f32, Steps)> =
            late.iter().enumerate().map(|(n, l)| (n as f32 * 40.0 + l, Steps::new(t + ms(n as f32 * 40.0), each))).collect();
        for at in 0..(late.len() * 40 + 200) {
            let now = t + ms(at as f32);
            for (made, s) in &mut frames {
                if s.made.is_none() && *made <= at as f32 {
                    s.made = Some(now);
                }
            }
            let Some((_, s)) = frames.front_mut() else { break };
            if s.made.is_some() && !s.begun() {
                left_out += s.begin(free, now, ms(40.0));
            }
            if let Some((_, out)) = s.take(now) {
                shown.push(at as f32);
                left_out += out;
            }
            if s.over() {
                free = s.due();
                frames.pop_front();
            }
        }
        assert!(frames.is_empty(), "every frame's own picture is shown");
        (shown, left_out)
    }

    #[test]
    fn pictures_made_long_after_the_present_are_evenly_apart() {
        for late in [5.0, 20.0, 30.0] {
            let (shown, out) = run(&[late; 20], 3);
            assert_eq!((shown.len(), out), (80, 0), "{late}");
            assert!(shown.windows(2).all(|w| (9.0..=11.0).contains(&(w[1] - w[0]))), "{late}: {shown:?}");
        }
    }

    #[test]
    fn a_frame_made_late_does_not_leave_the_rest_behind() {
        let mut late = [12.0; 30];
        late[10] = 45.0;
        let (shown, out) = run(&late, 3);
        assert!((1..=5).contains(&out), "{out}");
        // The last frame's own picture is no later than one made in time.
        assert!(*shown.last().unwrap() <= 29.0 * 40.0 + 12.0 + 30.0 + 5.0, "{shown:?}");
        assert!(shown.windows(2).all(|w| w[1] - w[0] >= 4.0), "never on top of each other: {shown:?}");
    }

    #[test]
    fn a_late_look_shows_the_newest_and_never_skips_the_titles_own() {
        let t = Instant::now();
        let mut s = Steps::new(t, 3);
        s.made = Some(t);
        assert_eq!(s.begin(None, t, ms(40.0)), 0);
        assert_eq!(s.take(t), Some((0, 0)));
        assert_eq!(s.take(t + ms(5.0)), None);
        assert_eq!(s.take(t + ms(21.0)), Some((2, 1)));
        assert_eq!(s.take(t + ms(200.0)), Some((3, 0)));
        assert!(s.over());
    }

    #[test]
    fn on_for_amd_unless_said() {
        assert!(wanted(None, true) && !wanted(None, false) && wanted(Some("1"), false) && !wanted(Some("0"), true));
    }
}
