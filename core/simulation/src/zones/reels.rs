//! The time lines of the engine that change the size and the speed of a bot (docs/app.md).
//!
//! Each of them runs once in a frame, for the whole time of that. One that begins during a frame runs in the same frame, if it has not
//! done so yet (0x143069f50, 0x143073960 and 0x143073d30 in Aimbeast). That is also so after the timers of the game (0x142d5faf0).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

/// A time line, in the numbers of the game (`UTimelineComponent`, 0x143079cb0).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reel {
    /// How long it is.
    length: f32,
    /// How fast it goes.
    rate: f32,
    /// Where it is.
    at: f32,
    /// Whether it goes back.
    is_back: bool,
    /// Whether it goes on.
    runs: bool,
}

/// What a time line tells after a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shown {
    /// Which part of it is behind it.
    pub share: f64,
    /// Whether it went back when it ended, if it has just done so.
    pub ended: Option<bool>,
}

impl Reel {
    /// Returns one that stands at its start.
    pub fn new(length: f64) -> Self {
        Self {
            length: length as f32,
            rate: 1.0,
            at: 0.0,
            is_back: false,
            runs: false,
        }
    }

    /// Lets it take some time for its whole way. Without any, it stands (`Divide_FloatFloat` and 0x1430772f0).
    pub fn last(&mut self, time: f64) {
        let time = time as f32;
        self.rate = if time == 0.0 { 0.0 } else { 1.0 / time };
    }

    /// Lets so much of its way pass in a second (`SetPlayRate`).
    pub fn run_at(&mut self, rate: f64) {
        self.rate = rate as f32;
    }

    /// Begins at its start (0x143073010).
    pub fn play_from_start(&mut self) {
        self.at = 0.0;
        self.play();
    }

    /// Goes back from its end (0x143075cc0).
    pub fn reverse_from_end(&mut self) {
        self.at = self.length;
        self.reverse();
    }

    /// Stands still where it is (0x143078eb0).
    pub fn stop(&mut self) {
        self.runs = false;
    }

    /// Stands still at its start (0x143078eb0 and 0x1430772c0).
    pub fn rewind(&mut self) {
        (self.at, self.runs) = (0.0, false);
    }

    /// Tells whether it goes on.
    pub fn runs(&self) -> bool {
        self.runs
    }

    /// Goes on from where it is (0x143072fe0).
    pub fn play(&mut self) {
        (self.is_back, self.runs) = (false, true);
    }

    /// Goes back from where it is (0x143075c90).
    pub fn reverse(&mut self) {
        (self.is_back, self.runs) = (true, true);
    }

    /// Goes on for a frame, if it runs. It only ends beyond its length or its start, and loses the rest of the frame then
    /// (0x143079cb0).
    pub fn step(&mut self, frame: f64) -> Option<Shown> {
        if !self.runs {
            return None;
        }
        let rate = if self.is_back { -self.rate } else { self.rate };
        let way = rate * frame as f32;
        let at = self.at + way;
        let (end, is_over) = if way > 0.0 {
            (self.length, at > self.length)
        } else {
            (0.0, at < 0.0)
        };
        self.at = if is_over { end } else { at };
        self.runs = !is_over;
        Some(Shown {
            share: f64::from(self.at / self.length),
            ended: is_over.then_some(self.is_back),
        })
    }
}

/// How a bot goes down to crouch and up again (`CrouchTL` in `AB_M_BOT`).
#[derive(Debug, Clone)]
pub struct Squat {
    /// The time line.
    reel: Reel,
    /// Whether the time line has run in this frame.
    has_run: bool,
    /// Whether it has already run for all of a frame of the body, which moves after it.
    is_ahead: bool,
    /// How wide and how long the middle part of its body was when it last measured it (`CrouchStartT`).
    pub from: Option<[f64; 2]>,
    /// Whether that was in this life.
    is_measured: bool,
}

impl Squat {
    /// Returns one that stands, with the time that the whole way down takes.
    pub fn new(time: f64) -> Self {
        Self {
            reel: Reel::new(time),
            has_run: false,
            is_ahead: false,
            from: None,
            is_measured: false,
        }
    }

    /// Goes down or up from now on (`AB_M_BOT` 58232 and 17437).
    pub fn go(&mut self, is_down: bool) {
        if is_down {
            self.reel.play()
        } else {
            self.reel.reverse()
        }
    }

    /// Dies (`Disable Bot` 871 and 1431 in `AB_M_BOT`). The next life measures its body anew (`Reset Crouch` 57016).
    pub fn die(&mut self) {
        self.reel.rewind();
        (self.has_run, self.is_ahead, self.is_measured) = (false, false, false);
    }

    /// Measures the middle part of its body, if it has not done so in this life (`CrouchATimer` 55842 in `AB_M_BOT`).
    pub fn measure(&mut self, middle: [f64; 2]) {
        if !self.is_measured {
            (self.from, self.is_measured) = (Some(middle), true);
        }
    }

    /// Measures the middle part of its body again if it already has in this life.
    pub fn renew(&mut self, middle: [f64; 2]) {
        if self.is_measured {
            self.from = Some(middle);
        }
    }

    /// Goes on for a frame if it has not done so yet, and returns which part of the way down is behind it.
    pub fn step(&mut self, frame: f64) -> Option<f64> {
        if self.has_run || self.is_ahead {
            return None;
        }
        let shown = self.reel.step(frame)?;
        self.has_run = true;
        Some(shown.share)
    }

    /// Ends a frame.
    pub fn rest(&mut self) {
        self.has_run = false;
    }

    /// Tells whether it goes on.
    pub fn runs(&self) -> bool {
        self.reel.runs
    }

    /// Notes whether it has already run for all of a frame of the body.
    pub fn lead(&mut self, is_ahead: bool) {
        self.is_ahead = is_ahead;
    }
}
