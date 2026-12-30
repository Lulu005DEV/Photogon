//! Playing the frames as a small preview in the panel. The document is not
//! touched while it plays, so nothing is half changed if the window is closed
//! or the picture saved meanwhile.

use photogon_core::doc::Timeline;

pub struct Play {
    /// The frame on show.
    pub at: usize,
    /// When the frame on show gives way to the next, in seconds of window time.
    pub next_at: f64,
    /// How many times it has played right through.
    pub plays: u32,
}

impl Play {
    pub fn start(timeline: &Timeline, from: usize, now: f64) -> Self {
        let at = from.min(timeline.frames.len().saturating_sub(1));
        let delay = timeline.frames.get(at).map_or(100, |f| f.delay_ms);
        Self {
            at,
            next_at: now + f64::from(delay) / 1000.0,
            plays: 0,
        }
    }

    /// Moves to the next frame when this one's time is up. Returns false once
    /// the animation has played as often as it should.
    pub fn advance(&mut self, timeline: &Timeline, now: f64) -> bool {
        let count = timeline.frames.len();
        if count == 0 {
            return false;
        }
        if self.at >= count {
            self.at = 0;
        }
        if now < self.next_at {
            return true;
        }
        self.at += 1;
        if self.at >= count {
            self.plays += 1;
            if timeline.loops.is_some_and(|n| self.plays >= n) {
                self.at = count - 1;
                return false;
            }
            self.at = 0;
        }
        self.next_at = now + f64::from(timeline.frames[self.at].delay_ms) / 1000.0;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use photogon_core::doc::Frame;

    fn timeline(delays: &[u32], loops: Option<u32>) -> Timeline {
        Timeline {
            frames: delays
                .iter()
                .map(|&delay_ms| Frame {
                    delay_ms,
                    layers: Vec::new(),
                })
                .collect(),
            loops,
        }
    }

    #[test]
    fn each_frame_stays_for_its_time_and_it_goes_round() {
        let t = timeline(&[100, 200], None);
        let mut play = Play::start(&t, 0, 0.0);
        assert!(play.advance(&t, 0.05));
        assert_eq!(play.at, 0, "not yet");
        assert!(play.advance(&t, 0.1));
        assert_eq!(play.at, 1);
        assert!(play.advance(&t, 0.25));
        assert_eq!(play.at, 1, "200 ms from 0.1 s is 0.3 s");
        assert!(play.advance(&t, 0.31));
        assert_eq!((play.at, play.plays), (0, 1));
    }

    #[test]
    fn it_stops_after_the_number_of_plays() {
        let t = timeline(&[10, 10], Some(2));
        let mut play = Play::start(&t, 0, 0.0);
        let mut now = 0.0;
        let mut steps = 0;
        while play.advance(&t, now) {
            now += 0.011;
            steps += 1;
            assert!(steps < 100, "it never stopped");
        }
        assert_eq!(play.plays, 2);
        assert_eq!(steps, 4, "two frames, twice");
    }

    #[test]
    fn a_timeline_that_shrinks_while_playing_does_not_break_it() {
        let t = timeline(&[10, 10, 10], None);
        let mut play = Play::start(&t, 2, 0.0);
        let shorter = timeline(&[10], None);
        assert!(play.advance(&shorter, 1.0));
        assert!(play.at < 1);
        assert!(!play.advance(&timeline(&[], None), 2.0));
    }
}
