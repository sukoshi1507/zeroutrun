// SPDX-License-Identifier: MIT
//! How fast the game really runs: pictures a second, the time to draw one and to send it to the screen. Shown by the
//! statistics line of the garage and written to the log every few seconds, because a green test on a PC proves nothing about
//! the panel.

use std::time::{Duration, Instant};
use zeroutrun_core::Mode;

/// How often a line goes to the log.
const REPORT_EVERY: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct Stats {
    /// Pictures in the last whole second.
    pub fps: u32,
    /// Mean time to draw one in that second, in microseconds.
    pub mean_draw_us: u32,
    second_start: Option<Instant>,
    report_start: Option<Instant>,
    frames: u32,
    draw: Duration,
    present: Duration,
    worst: Duration,
    rows: usize,
    // totals since the last report
    r_frames: u32,
    r_draw: Duration,
    r_present: Duration,
    r_worst: Duration,
    r_rows: usize,
}

impl Stats {
    pub fn frame(&mut self, draw: Duration, present: Duration, rows: usize) {
        self.frames += 1;
        self.draw += draw;
        self.present += present;
        self.worst = self.worst.max(draw + present);
        self.rows += rows;
    }

    /// Call often: rolls the second over, and gives the line for the log when it is time.
    pub fn report(&mut self, now: Instant, mode: Mode) -> Option<String> {
        let second = *self.second_start.get_or_insert(now);
        self.report_start.get_or_insert(now);
        if now.duration_since(second) < Duration::from_secs(1) {
            return None;
        }
        self.fps = self.frames;
        self.mean_draw_us =
            if self.frames > 0 { u32::try_from(self.draw.as_micros() / u128::from(self.frames)).unwrap_or(u32::MAX) } else { 0 };
        self.r_frames += self.frames;
        self.r_draw += self.draw;
        self.r_present += self.present;
        self.r_worst = self.r_worst.max(self.worst);
        self.r_rows += self.rows;
        (self.frames, self.draw, self.present, self.worst, self.rows) = (0, Duration::ZERO, Duration::ZERO, Duration::ZERO, 0);
        self.second_start = Some(now);
        if now.duration_since(self.report_start.unwrap_or(now)) < REPORT_EVERY {
            return None;
        }
        let secs = now.duration_since(self.report_start.unwrap_or(now)).as_secs_f32();
        let n = self.r_frames.max(1);
        let line = format!(
            "{mode:?}: {:.1} fps, draw {:.2} ms, send {:.2} ms ({} rows), worst {:.1} ms",
            self.r_frames as f32 / secs,
            self.r_draw.as_secs_f32() * 1000.0 / n as f32,
            self.r_present.as_secs_f32() * 1000.0 / n as f32,
            self.r_rows / n as usize,
            self.r_worst.as_secs_f32() * 1000.0,
        );
        self.report_start = Some(now);
        (self.r_frames, self.r_draw, self.r_present, self.r_worst, self.r_rows) = (0, Duration::ZERO, Duration::ZERO, Duration::ZERO, 0);
        Some(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_counts_the_pictures_of_each_second_and_reports_every_five() {
        let mut s = Stats::default();
        let t0 = Instant::now();
        let mut lines = Vec::new();
        assert!(s.report(t0, Mode::Racing).is_none(), "the first call only starts the clock");
        for sec in 1..=10u64 {
            for _ in 0..30 {
                s.frame(Duration::from_micros(4000), Duration::from_micros(1000), 60);
            }
            if let Some(l) = s.report(t0 + Duration::from_secs(sec), Mode::Racing) {
                lines.push(l);
            }
            if sec == 1 {
                assert_eq!((s.fps, s.mean_draw_us), (30, 4000));
            }
        }
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines[0].contains("Racing") && lines[0].contains("draw 4.00 ms") && lines[0].contains("60 rows"), "{}", lines[0]);
    }

    #[test]
    fn nothing_to_say_before_a_second_has_passed() {
        let mut s = Stats::default();
        let t0 = Instant::now();
        s.frame(Duration::ZERO, Duration::ZERO, 0);
        assert!(s.report(t0, Mode::Title).is_none());
        assert_eq!(s.fps, 0);
    }
}
