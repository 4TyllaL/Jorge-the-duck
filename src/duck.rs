//! Máquina de estados do pato: escolhe pose e cara pelo que está acontecendo,
//! e guarda a irritação escondida do Modo Trash.

use crate::sprite::{Face, Pose};

/// Exact irritation increments agreed in the specification (Trash Mode only).
pub const IRRITATION_SQUEEZE: f32 = 0.24;
pub const IRRITATION_TALK: f32 = 0.13;
pub const IRRITATION_DRAG_STEP: f32 = 0.08;
pub const DRAG_IRRITATION_DIST_PX: f32 = 260.0;
pub const IRRITATION_DECAY_DELAY_SECS: f32 = 6.0;
pub const IRRITATION_DECAY_RATE_PER_SEC: f32 = 0.018;
pub const IRRITATION_FULL_RESET_SECS: f32 = 90.0;

/// Mola do corpo, em linhas do desenho: positivo achata, negativo estica.
const SPRING_K: f32 = 300.0;
const SPRING_DAMP: f32 = 13.0;
/// Quanto o aperto cresce segurando, e em quanto tempo.
const PRESS_START: f32 = 2.0;
const PRESS_FULL: f32 = 6.0;
const PRESS_TAU: f32 = 0.22;
/// Passo fixo da mola, para não explodir com quadros longos.
const SPRING_STEP: f32 = 0.004;
const GRABBED_SECS: f32 = 0.18;
const HANG_FRAME_SECS: f32 = 0.16;

/// High-level behavioral mood of the duck.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuckMood {
    Idle,
    Listening,
    Dragging,
    Squeezed,
    Reaction,
}

/// Hidden irritation tier (Trash Mode only; never displayed as a meter).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IrritationTier {
    Low,
    Medium,
    High,
    Max,
}

/// Pure character animation and hidden irritation state (zero Win32 dependencies).
#[derive(Debug, Clone)]
pub struct DuckState {
    pub mood: DuckMood,
    pub holding: bool,
    hold_secs: f32,
    drag_secs: f32,
    drag_distance_acc: f32,
    airborne: bool,

    squash: f32,
    squash_vel: f32,

    pub blinking: bool,
    breathe_up: bool,
    blink_timer_secs: f32,
    breathe_timer_secs: f32,
    blink_seq: u32,

    /// Hidden Trash Mode irritation (0.0..=1.0). Never affects Normal Mode politeness.
    pub irritation: f32,
    idle_since_interaction: f32,

    /// O que o passeio pede enquanto o pato está à toa.
    pub idle_act: Option<(Pose, Option<Face>)>,
}

impl Default for DuckState {
    fn default() -> Self {
        Self {
            mood: DuckMood::Idle,
            holding: false,
            hold_secs: 0.0,
            drag_secs: 0.0,
            drag_distance_acc: 0.0,
            airborne: false,
            squash: 0.0,
            squash_vel: 0.0,
            blinking: false,
            breathe_up: false,
            blink_timer_secs: 3.4,
            breathe_timer_secs: 1.6,
            blink_seq: 1,
            irritation: 0.0,
            idle_since_interaction: 0.0,
            idle_act: None,
        }
    }
}

impl DuckState {
    fn interrupt(&mut self) {
        self.holding = false;
        self.hold_secs = 0.0;
        self.blinking = false;
        self.airborne = false;
        self.idle_act = None;
        self.idle_since_interaction = 0.0;
    }

    pub fn begin_press(&mut self) {
        self.interrupt();
        self.holding = true;
        self.mood = DuckMood::Squeezed;
        // Resposta no mesmo quadro do clique.
        self.squash = self.squash.max(PRESS_START);
        self.squash_vel = 0.0;
    }

    pub fn begin_drag(&mut self) {
        self.interrupt();
        self.drag_secs = 0.0;
        self.drag_distance_acc = 0.0;
        self.mood = DuckMood::Dragging;
        // Puxado pelo alto: estica.
        self.squash_vel -= 45.0;
    }

    /// Accumulate drag distance for Trash Mode irritation.
    pub fn update_drag_motion(&mut self, dx: i32, dy: i32, trash_mode: bool) {
        self.idle_since_interaction = 0.0;
        if !trash_mode {
            return;
        }
        self.drag_distance_acc += ((dx * dx + dy * dy) as f32).sqrt();
        while self.drag_distance_acc >= DRAG_IRRITATION_DIST_PX {
            self.drag_distance_acc -= DRAG_IRRITATION_DIST_PX;
            self.add_irritation(IRRITATION_DRAG_STEP);
        }
    }

    /// Saiu do chão (solto, arremessado ou pulinho).
    pub fn start_fall(&mut self) {
        if self.mood == DuckMood::Dragging {
            self.mood = DuckMood::Idle;
        }
        self.airborne = true;
    }

    /// Deslizando no chão: já não está no ar, mas ainda não parou.
    pub fn touch_floor(&mut self) {
        self.airborne = false;
    }

    /// Bateu no chão; `settled = false` significa que ainda vai quicar.
    pub fn land(&mut self, impact: f32, settled: bool) {
        self.airborne = !settled;
        if impact < 0.15 {
            return;
        }
        self.squash = self.squash.max(impact * 4.0);
        self.squash_vel = impact * 45.0;
    }

    /// Bateu na lateral: espremido de lado, o corpo sobe.
    pub fn hit_wall(&mut self, strength: f32) {
        self.squash_vel -= 25.0 + 55.0 * strength.clamp(0.0, 1.0);
    }

    /// Cancel press/drag cleanly if Windows revokes pointer capture.
    pub fn cancel_press(&mut self) {
        self.holding = false;
        self.hold_secs = 0.0;
        if matches!(self.mood, DuckMood::Squeezed | DuckMood::Dragging) {
            self.mood = DuckMood::Idle;
        }
    }

    /// Soltou o botão sem arrastar. Cada ação conta **uma** vez.
    pub fn release_press(&mut self, was_squeeze: bool, trash_mode: bool) {
        self.interrupt();
        if was_squeeze {
            // A mola passa do ponto sozinha: é a volta elástica.
            self.mood = DuckMood::Reaction;
        } else {
            self.mood = DuckMood::Listening;
            self.squash = self.squash.max(PRESS_START);
        }
        if trash_mode {
            self.add_irritation(if was_squeeze {
                IRRITATION_SQUEEZE
            } else {
                IRRITATION_TALK
            });
        }
    }

    /// Record a Talk interaction from the context menu (counted once).
    pub fn note_talk(&mut self, trash_mode: bool) {
        self.interrupt();
        self.mood = DuckMood::Listening;
        if trash_mode {
            self.add_irritation(IRRITATION_TALK);
        }
    }

    pub fn add_irritation(&mut self, amount: f32) {
        self.irritation = (self.irritation + amount).clamp(0.0, 1.0);
        self.idle_since_interaction = 0.0;
    }

    pub fn decay_irritation(&mut self, dt: f32) {
        if self.holding || self.mood == DuckMood::Dragging {
            return;
        }
        self.idle_since_interaction += dt;
        if self.idle_since_interaction >= IRRITATION_FULL_RESET_SECS {
            self.irritation = 0.0;
        } else if self.idle_since_interaction >= IRRITATION_DECAY_DELAY_SECS
            && self.irritation > 0.0
        {
            self.irritation = (self.irritation - IRRITATION_DECAY_RATE_PER_SEC * dt).max(0.0);
        }
    }

    pub fn irritation_tier(&self) -> IrritationTier {
        if self.irritation >= 0.85 {
            IrritationTier::Max
        } else if self.irritation >= 0.58 {
            IrritationTier::High
        } else if self.irritation >= 0.28 {
            IrritationTier::Medium
        } else {
            IrritationTier::Low
        }
    }

    /// Cara que a irritação impõe (só no Modo Trash).
    fn cross_face(&self, trash_mode: bool) -> Option<Face> {
        if !trash_mode {
            return None;
        }
        match self.irritation_tier() {
            IrritationTier::Max => Some(Face::Exhausted),
            IrritationTier::High => Some(Face::Angry),
            IrritationTier::Medium => Some(Face::Annoyed),
            IrritationTier::Low => None,
        }
    }

    fn face(&self, trash_mode: bool) -> Face {
        let cross = self.cross_face(trash_mode);
        match self.mood {
            DuckMood::Reaction if trash_mode => match self.irritation_tier() {
                IrritationTier::Max => Face::Exhausted,
                IrritationTier::High | IrritationTier::Medium => Face::Angry,
                IrritationTier::Low => Face::Annoyed,
            },
            DuckMood::Reaction | DuckMood::Listening => cross.unwrap_or(Face::Curious),
            DuckMood::Dragging if self.drag_secs < GRABBED_SECS => cross.unwrap_or(Face::Startled),
            _ if self.airborne => cross.unwrap_or(Face::Startled),
            DuckMood::Idle if self.blinking => Face::Blink,
            _ => cross.unwrap_or(Face::Normal),
        }
    }

    /// Altura atual do corpo em linhas inteiras.
    fn level(&self) -> i32 {
        self.squash.round() as i32
    }

    fn pose(&self) -> Pose {
        match self.mood {
            DuckMood::Dragging if self.drag_secs < GRABBED_SECS => Pose::Grabbed,
            DuckMood::Dragging => {
                if (((self.drag_secs - GRABBED_SECS) / HANG_FRAME_SECS) as u32).is_multiple_of(2) {
                    Pose::HangA
                } else {
                    Pose::HangB
                }
            }
            _ if self.airborne => Pose::Fall,
            _ if self.level() >= 6 => Pose::Press3,
            _ if self.level() >= 4 => Pose::Press2,
            _ if self.level() >= 2 || self.holding => Pose::Press1,
            DuckMood::Idle if self.breathe_up && self.level() == 0 => Pose::Breathe,
            _ => Pose::Stand,
        }
    }

    /// Linhas a achatar (ou esticar, se negativo) por cima da pose desenhada.
    pub fn squash_rows(&self) -> i32 {
        let drawn = match self.pose() {
            Pose::Press1 => 2,
            Pose::Press2 => 4,
            Pose::Press3 => 6,
            _ => 0,
        };
        (self.level() - drawn).clamp(-3, 2)
    }

    pub fn current_look(&self, trash_mode: bool) -> (Pose, Face) {
        let at_ease = self.mood == DuckMood::Idle && !self.airborne && self.level() == 0;
        if let Some((pose, face)) = self.idle_act.filter(|_| at_ease) {
            let face = self.cross_face(trash_mode).or(face);
            return (pose, face.unwrap_or(Face::Normal));
        }
        (self.pose(), self.face(trash_mode))
    }

    fn step_spring(&mut self, dt: f32) {
        let target = if self.holding {
            let grown = 1.0 - (-self.hold_secs / PRESS_TAU).exp();
            PRESS_START + (PRESS_FULL - PRESS_START) * grown
        } else {
            0.0
        };
        let mut left = dt;
        while left > 0.0 {
            let h = left.min(SPRING_STEP);
            left -= h;
            let pull = SPRING_K * (target - self.squash) - SPRING_DAMP * self.squash_vel;
            self.squash_vel += pull * h;
            self.squash = (self.squash + self.squash_vel * h).clamp(-3.0, 7.0);
        }
        if !self.holding && self.squash.abs() < 0.2 && self.squash_vel.abs() < 3.0 {
            self.squash = 0.0;
            self.squash_vel = 0.0;
        }
    }

    /// Advance press, drag and the body spring. Returns `(look_changed, keep_fast_timer)`.
    pub fn tick_active(&mut self, dt: f32, trash_mode: bool) -> (bool, bool) {
        let dt = dt.clamp(0.0, 0.05);
        let before = (self.current_look(trash_mode), self.squash_rows());

        if self.holding {
            self.hold_secs += dt;
        }
        if self.mood == DuckMood::Dragging {
            self.drag_secs += dt;
        }
        self.step_spring(dt);

        let active = self.holding
            || self.mood == DuckMood::Dragging
            || self.squash != 0.0
            || self.squash_vel != 0.0;
        (
            before != (self.current_look(trash_mode), self.squash_rows()),
            active,
        )
    }

    /// Parado de propósito (pausa ou movimento reduzido): não pisca nem respira.
    /// `asleep` mostra que está pausado. A irritação continua passando.
    pub fn tick_still(&mut self, elapsed_secs: f32, asleep: bool) {
        self.decay_irritation(elapsed_secs);
        self.blinking = false;
        self.breathe_up = false;
        self.idle_act = asleep.then_some((Pose::SleepA, Some(Face::Blink)));
    }

    /// Advance subtle idle blink/breathing and irritation decay.
    /// Returns `(needs_redraw, next_wait_ms)`.
    pub fn tick_idle(&mut self, elapsed_secs: f32) -> (bool, u32) {
        self.decay_irritation(elapsed_secs);
        if self.mood != DuckMood::Idle || self.holding || self.airborne || self.level() != 0 {
            return (false, 400);
        }

        let mut redraw = false;

        self.blink_timer_secs -= elapsed_secs;
        if self.blink_timer_secs <= 0.0 {
            redraw = true;
            if self.blinking {
                self.blinking = false;
                self.blink_seq = self
                    .blink_seq
                    .wrapping_mul(1_664_525)
                    .wrapping_add(1_013_904_223);
                let frac = (self.blink_seq & 0xFF) as f32 / 255.0;
                self.blink_timer_secs = 2.8 + frac * 2.6;
            } else {
                self.blinking = true;
                self.blink_timer_secs = 0.14;
            }
        }

        self.breathe_timer_secs -= elapsed_secs;
        if self.breathe_timer_secs <= 0.0 {
            redraw = true;
            self.breathe_up = !self.breathe_up;
            self.breathe_timer_secs = 1.6;
        }

        let next_secs = self
            .blink_timer_secs
            .min(self.breathe_timer_secs)
            .clamp(0.10, 2.0);
        (redraw, (next_secs * 1000.0).round() as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standing_still_drops_idle_motion_and_shows_sleep_only_when_paused() {
        let mut d = DuckState {
            blinking: true,
            breathe_up: true,
            irritation: 0.5,
            ..DuckState::default()
        };
        d.tick_still(1.0, false);
        assert_eq!(d.current_look(false), (Pose::Stand, Face::Normal));
        d.tick_still(30.0, true);
        assert_eq!(d.current_look(false), (Pose::SleepA, Face::Blink));
        assert!(d.irritation < 0.5);
        // Pausado ele ainda atende: apertado, mostra o aperto.
        d.begin_press();
        d.tick_still(1.0, true);
        assert_ne!(d.current_look(false).0, Pose::SleepA);
        d.tick_still(1.0, false);
        assert_eq!(d.idle_act, None);
    }

    fn run(d: &mut DuckState, secs: f32) {
        for _ in 0..(secs / 0.01).round() as u32 {
            d.tick_active(0.01, false);
        }
    }

    /// Altura visível a cada quadro durante `secs`.
    fn levels(d: &mut DuckState, secs: f32) -> Vec<i32> {
        (0..(secs / 0.01).round() as u32)
            .map(|_| {
                d.tick_active(0.01, false);
                d.level()
            })
            .collect()
    }

    #[test]
    fn press_flattens_progressively_from_the_first_frame() {
        let mut d = DuckState::default();
        d.begin_press();
        assert_eq!(d.current_look(false).0, Pose::Press1);
        let seen = levels(&mut d, 0.8);
        assert!(
            seen.windows(2).all(|w| (w[1] - w[0]).abs() <= 1),
            "{seen:?}"
        );
        assert_eq!(d.current_look(false).0, Pose::Press3);
    }

    #[test]
    fn release_overshoots_and_comes_to_rest() {
        let mut d = DuckState::default();
        d.begin_press();
        run(&mut d, 0.8);
        d.release_press(true, false);
        let seen = levels(&mut d, 1.2);
        assert!(seen.iter().any(|&l| l < 0), "sem volta elástica: {seen:?}");
        assert_eq!(d.current_look(false), (Pose::Stand, Face::Curious));
        assert_eq!(d.squash_rows(), 0);
        assert!(!d.tick_active(0.01, false).1, "timer rápido ficou ligado");
    }

    #[test]
    fn repeated_and_interrupted_presses_stay_in_range() {
        let mut d = DuckState::default();
        for _ in 0..40 {
            d.begin_press();
            run(&mut d, 0.03);
            d.release_press(true, false);
            run(&mut d, 0.02);
            d.begin_drag();
            run(&mut d, 0.02);
            d.cancel_press();
            assert!((-3..=7).contains(&d.level()));
        }
        run(&mut d, 2.0);
        assert_eq!(d.level(), 0);
    }

    #[test]
    fn a_long_frame_does_not_blow_up_the_spring() {
        let mut d = DuckState::default();
        d.begin_press();
        d.tick_active(30.0, false);
        assert!((0..=7).contains(&d.level()));
    }

    #[test]
    fn drag_startles_then_dangles() {
        let mut d = DuckState::default();
        d.begin_drag();
        assert_eq!(d.current_look(false), (Pose::Grabbed, Face::Startled));
        run(&mut d, 0.22);
        assert_eq!(d.current_look(false), (Pose::HangA, Face::Normal));
        run(&mut d, 0.16);
        assert_eq!(d.current_look(false).0, Pose::HangB);
    }

    #[test]
    fn hard_landing_squashes_more_than_a_soft_one() {
        let peak = |impact: f32| {
            let mut d = DuckState::default();
            d.start_fall();
            d.land(impact, true);
            levels(&mut d, 0.3).into_iter().max().unwrap()
        };
        assert!(peak(0.9) > peak(0.25));
        assert!(peak(0.25) >= 1);
    }

    #[test]
    fn wall_hit_stretches() {
        let mut d = DuckState::default();
        d.start_fall();
        d.hit_wall(1.0);
        d.tick_active(0.03, false);
        assert_eq!(d.current_look(false).0, Pose::Fall);
        assert!(d.squash_rows() < 0);
    }

    #[test]
    fn trash_face_survives_airborne() {
        let mut d = DuckState::default();
        d.add_irritation(0.6);
        d.begin_drag();
        d.start_fall();
        assert_eq!(d.current_look(true), (Pose::Fall, Face::Angry));
    }

    #[test]
    fn trash_mode_irritation_exact_increments_and_decay() {
        let mut d = DuckState::default();
        // Normal Mode never accumulates irritation.
        d.release_press(true, false);
        d.note_talk(false);
        assert_eq!(d.irritation, 0.0);

        d.release_press(true, true);
        assert!((d.irritation - 0.24).abs() < 1e-4);
        d.note_talk(true);
        assert!((d.irritation - 0.37).abs() < 1e-4);
        d.begin_drag();
        d.update_drag_motion(260, 0, true);
        assert!((d.irritation - 0.45).abs() < 1e-4);

        const {
            assert!(IRRITATION_SQUEEZE > IRRITATION_TALK);
            assert!(IRRITATION_TALK > IRRITATION_DRAG_STEP);
        }

        d.start_fall();
        d.decay_irritation(10.0);
        assert!(d.irritation < 0.45);
        d.decay_irritation(90.0);
        assert_eq!(d.irritation, 0.0);
    }

    #[test]
    fn idle_breathe_and_blink_alternate_cleanly() {
        let mut d = DuckState::default();
        assert_eq!(d.current_look(false).0, Pose::Stand);
        assert!(d.tick_idle(1.7).0);
        assert_eq!(d.current_look(false).0, Pose::Breathe);
        let (redraw, next_ms) = d.tick_idle(1.8);
        assert!(redraw);
        assert_eq!(d.current_look(false).1, Face::Blink);
        assert!(next_ms <= 200);
    }
}
