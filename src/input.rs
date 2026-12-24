//! Input gesture state machine + short pointer velocity ring buffer.
//! Mutually exclusive modes: `Idle` / `Pressing` / `Dragging`.
//! Dragging always takes priority once pointer movement exceeds the DPI-scaled threshold.

use std::time::Instant;

/// Pointer movement (logical pixels at 96 DPI) before a press becomes a drag.
pub const BASE_DRAG_THRESHOLD_PX: f32 = 6.0;

/// Hold duration after which releasing counts as an Anger Mode squeeze reaction
/// rather than a quick dialogue tap. (Visual squash begins IMMEDIATELY on mouse-down.)
pub const SQUEEZE_THRESHOLD_SECS: f32 = 0.20;

/// Only pointer samples within this recent window contribute to throw velocity.
const VELOCITY_WINDOW_SECS: f32 = 0.12;
const MAX_SAMPLES: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerMode {
    Idle,
    Pressing,
    Dragging,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveAction {
    None,
    StartDrag,
    MoveWindow { x: i32, y: i32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ReleaseAction {
    None,
    Tap,
    Squeeze,
    DragEnd { x: i32, y: i32, vx: f32, vy: f32 },
}

#[derive(Debug, Clone, Copy)]
struct PointerSample {
    x: i32,
    y: i32,
    t: Instant,
}

#[derive(Debug, Clone)]
pub struct InputState {
    mode: PointerMode,
    start_cursor_x: i32,
    start_cursor_y: i32,
    start_win_x: i32,
    start_win_y: i32,
    samples: [Option<PointerSample>; MAX_SAMPLES],
    sample_head: usize,
}

impl Default for InputState {
    fn default() -> Self {
        Self {
            mode: PointerMode::Idle,
            start_cursor_x: 0,
            start_cursor_y: 0,
            start_win_x: 0,
            start_win_y: 0,
            samples: [None; MAX_SAMPLES],
            sample_head: 0,
        }
    }
}

impl InputState {
    pub fn mode(&self) -> PointerMode {
        self.mode
    }

    /// DPI reflow moves the window without moving the pointer. Keep the next
    /// drag sample continuous without inventing cursor motion or throw speed.
    pub fn translate_window(&mut self, dx: i32, dy: i32) {
        if self.mode != PointerMode::Idle {
            self.start_win_x += dx;
            self.start_win_y += dy;
        }
    }

    #[cfg(test)]
    pub fn pointer_down(&mut self, cursor_x: i32, cursor_y: i32, win_x: i32, win_y: i32) {
        self.pointer_down_at(cursor_x, cursor_y, win_x, win_y, Instant::now());
    }

    pub fn pointer_down_at(
        &mut self,
        cursor_x: i32,
        cursor_y: i32,
        win_x: i32,
        win_y: i32,
        now: Instant,
    ) {
        self.mode = PointerMode::Pressing;
        self.start_cursor_x = cursor_x;
        self.start_cursor_y = cursor_y;
        self.start_win_x = win_x;
        self.start_win_y = win_y;
        self.samples = [None; MAX_SAMPLES];
        self.sample_head = 0;
        self.record_sample(cursor_x, cursor_y, now);
    }

    fn record_sample(&mut self, x: i32, y: i32, t: Instant) {
        self.samples[self.sample_head] = Some(PointerSample { x, y, t });
        self.sample_head = (self.sample_head + 1) % MAX_SAMPLES;
    }

    /// Estimate release velocity (px/s) from recent samples within `VELOCITY_WINDOW_SECS`.
    pub fn release_velocity_at(&self, now: Instant) -> (f32, f32) {
        let mut oldest: Option<PointerSample> = None;
        let mut newest: Option<PointerSample> = None;

        for s in self.samples.iter().flatten() {
            let age = now.saturating_duration_since(s.t).as_secs_f32();
            if age > VELOCITY_WINDOW_SECS {
                continue;
            }
            if oldest.is_none_or(|o| s.t < o.t) {
                oldest = Some(*s);
            }
            if newest.is_none_or(|n| s.t >= n.t) {
                newest = Some(*s);
            }
        }

        let (Some(a), Some(b)) = (oldest, newest) else {
            return (0.0, 0.0);
        };
        let dt = b.t.saturating_duration_since(a.t).as_secs_f32();
        if dt < 0.008 {
            return (0.0, 0.0);
        }
        ((b.x - a.x) as f32 / dt, (b.y - a.y) as f32 / dt)
    }

    #[cfg(test)]
    pub fn pointer_move(
        &mut self,
        cursor_x: i32,
        cursor_y: i32,
        drag_threshold_px: f32,
    ) -> MoveAction {
        self.pointer_move_at(cursor_x, cursor_y, drag_threshold_px, Instant::now())
    }

    pub fn pointer_move_at(
        &mut self,
        cursor_x: i32,
        cursor_y: i32,
        drag_threshold_px: f32,
        now: Instant,
    ) -> MoveAction {
        let dx = cursor_x - self.start_cursor_x;
        let dy = cursor_y - self.start_cursor_y;

        match self.mode {
            PointerMode::Idle => MoveAction::None,
            PointerMode::Pressing => {
                let dist_sq = (dx as f32) * (dx as f32) + (dy as f32) * (dy as f32);
                if dist_sq >= drag_threshold_px * drag_threshold_px {
                    self.mode = PointerMode::Dragging;
                    self.record_sample(cursor_x, cursor_y, now);
                    MoveAction::StartDrag
                } else {
                    MoveAction::None
                }
            }
            PointerMode::Dragging => {
                self.record_sample(cursor_x, cursor_y, now);
                MoveAction::MoveWindow {
                    x: self.start_win_x + dx,
                    y: self.start_win_y + dy,
                }
            }
        }
    }

    #[cfg(test)]
    pub fn pointer_up(&mut self, cursor_x: i32, cursor_y: i32, hold_secs: f32) -> ReleaseAction {
        self.pointer_up_at(cursor_x, cursor_y, hold_secs, Instant::now())
    }

    pub fn pointer_up_at(
        &mut self,
        cursor_x: i32,
        cursor_y: i32,
        hold_secs: f32,
        now: Instant,
    ) -> ReleaseAction {
        let action = match self.mode {
            PointerMode::Idle => ReleaseAction::None,
            PointerMode::Pressing => {
                if hold_secs >= SQUEEZE_THRESHOLD_SECS {
                    ReleaseAction::Squeeze
                } else {
                    ReleaseAction::Tap
                }
            }
            PointerMode::Dragging => {
                self.record_sample(cursor_x, cursor_y, now);
                let (vx, vy) = self.release_velocity_at(now);
                let dx = cursor_x - self.start_cursor_x;
                let dy = cursor_y - self.start_cursor_y;
                ReleaseAction::DragEnd {
                    x: self.start_win_x + dx,
                    y: self.start_win_y + dy,
                    vx,
                    vy,
                }
            }
        };
        self.mode = PointerMode::Idle;
        action
    }

    pub fn cancel(&mut self) {
        self.mode = PointerMode::Idle;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn dpi_reflow_keeps_drag_continuous_without_changing_throw_velocity() {
        let mut input = InputState::default();
        let start = Instant::now();
        input.pointer_down_at(100, 100, 0, 0, start);
        input.pointer_move_at(120, 100, 6.0, start + Duration::from_millis(20));
        input.pointer_move_at(140, 100, 6.0, start + Duration::from_millis(40));
        let velocity = input.release_velocity_at(start + Duration::from_millis(40));
        input.translate_window(-120, -104);
        assert_eq!(
            input.pointer_move_at(140, 100, 6.0, start + Duration::from_millis(40)),
            MoveAction::MoveWindow { x: -80, y: -104 }
        );
        assert_eq!(
            input.release_velocity_at(start + Duration::from_millis(40)),
            velocity
        );
        assert_eq!(input.mode(), PointerMode::Dragging);
    }

    #[test]
    fn quick_click_triggers_tap() {
        let mut s = InputState::default();
        s.pointer_down(100, 100, 50, 50);
        assert_eq!(s.mode(), PointerMode::Pressing);
        assert_eq!(s.pointer_move(102, 101, 6.0), MoveAction::None);
        assert_eq!(s.pointer_up(102, 101, 0.08), ReleaseAction::Tap);
        assert_eq!(s.mode(), PointerMode::Idle);
    }

    #[test]
    fn long_hold_triggers_squeeze_release() {
        let mut s = InputState::default();
        s.pointer_down(100, 100, 50, 50);
        assert_eq!(s.pointer_up(100, 100, 0.35), ReleaseAction::Squeeze);
        assert_eq!(s.mode(), PointerMode::Idle);
    }

    #[test]
    fn movement_over_threshold_prioritizes_drag_and_captures_throw_velocity() {
        let mut s = InputState::default();
        let t0 = Instant::now();
        s.pointer_down_at(100, 100, 50, 50, t0);
        let t1 = t0 + Duration::from_millis(20);
        assert_eq!(s.pointer_move_at(120, 100, 6.0, t1), MoveAction::StartDrag);
        let t2 = t1 + Duration::from_millis(20);
        assert_eq!(
            s.pointer_move_at(160, 100, 6.0, t2),
            MoveAction::MoveWindow { x: 110, y: 50 }
        );
        let t3 = t2 + Duration::from_millis(20);
        match s.pointer_up_at(200, 100, 0.06, t3) {
            ReleaseAction::DragEnd { x, y, vx, vy } => {
                assert_eq!((x, y), (150, 50));
                assert!(
                    vx > 1200.0,
                    "expected strong rightward throw velocity, got {vx}"
                );
                assert!(vy.abs() < 1.0);
            }
            other => panic!("expected DragEnd, got {other:?}"),
        }
    }

    #[test]
    fn velocity_ignores_old_slow_drag_history() {
        let mut s = InputState::default();
        let t0 = Instant::now();
        s.pointer_down_at(0, 0, 0, 0, t0);
        // Slow move 500ms ago should NOT dilute recent flick velocity.
        let t1 = t0 + Duration::from_millis(20);
        s.pointer_move_at(10, 0, 6.0, t1);
        let t2 = t0 + Duration::from_millis(500);
        s.pointer_move_at(10, 0, 6.0, t2);
        let t3 = t2 + Duration::from_millis(20);
        s.pointer_move_at(50, 0, 6.0, t3);
        let (vx, _) = s.release_velocity_at(t3);
        assert!(vx > 1800.0, "stale sample diluted velocity: {vx}");
    }

    #[test]
    fn drag_threshold_scales_with_dpi() {
        let mut s = InputState::default();
        s.pointer_down(100, 100, 0, 0);
        assert_eq!(s.pointer_move(108, 100, 12.0), MoveAction::None);
        assert_eq!(s.pointer_move(113, 100, 12.0), MoveAction::StartDrag);
    }
}
