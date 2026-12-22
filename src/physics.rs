//! Peso do pato: gravidade, quique no chão e nas laterais, e o balanço de quem
//! está pendurado. Zero Win32 — testável.

use crate::system::Bounds;

/// Valores em px/s na escala 4 (96 DPI); crescem junto com o pato.
const GRAVITY: f32 = 2600.0;
const MAX_THROW_SPEED: f32 = 2600.0;
const BOUNCE_MIN_SPEED: f32 = 420.0;
const HOP_SPEED: f32 = 380.0;
const BOUNCE_RESTITUTION: f32 = 0.38;
const FLOOR_FRICTION: f32 = 0.55;
/// Desaceleração de quem desliza na barra, em px/s².
const SLIDE_FRICTION: f32 = 1500.0;
const SLIDE_STOP_SPEED: f32 = 40.0;
const WALL_RESTITUTION: f32 = 0.55;
/// Velocidade de impacto que vale `impact = 1.0`.
const FULL_IMPACT_SPEED: f32 = 1600.0;

#[derive(Debug, Clone)]
pub struct DuckPhysics {
    /// Canto superior esquerdo da janela, em pixels de tela.
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
    pub airborne: bool,
    /// Deslocamento horizontal (pixels lógicos) da parte de baixo do pato.
    pub lean: f32,
    lean_vel: f32,
    target_lean: f32,
}

pub struct StepCtx {
    pub dt: f32,
    pub dragging: bool,
    pub bounds: Bounds,
    pub win_w: f32,
    /// Distância do topo da janela até a sola do pato.
    pub sole_px: f32,
    /// Margem transparente da janela nas laterais e no topo, que pode sair da tela.
    pub pad_x: f32,
    pub pad_y: f32,
    /// Pixels de tela por pixel lógico.
    pub scale: f32,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct StepOut {
    pub moved: bool,
    pub active: bool,
    /// Força (0..=1) de uma batida no chão neste passo.
    pub impact: Option<f32>,
    /// Assentou no chão neste passo.
    pub settled: bool,
    /// Força (0..=1) de uma batida na lateral neste passo.
    pub wall: Option<f32>,
    /// Apoiado no chão (parado ou deslizando).
    pub grounded: bool,
}

impl DuckPhysics {
    pub fn new(x: f32, y: f32) -> Self {
        Self {
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            airborne: false,
            lean: 0.0,
            lean_vel: 0.0,
            target_lean: 0.0,
        }
    }

    pub fn set_position(&mut self, x: f32, y: f32) {
        self.x = x;
        self.y = y;
    }

    /// Pego (ou apertado): para na hora.
    pub fn grab(&mut self) {
        self.vx = 0.0;
        self.vy = 0.0;
        self.airborne = false;
        self.target_lean = 0.0;
    }

    pub fn drag_step(&mut self, x: f32, y: f32, dx: f32, dt: f32) {
        self.x = x;
        self.y = y;
        let vel_x = if dt > 0.002 { dx / dt } else { dx * 60.0 };
        // A parte de baixo fica para trás do movimento.
        self.target_lean = (-vel_x / 320.0).clamp(-4.0, 4.0);
    }

    /// Solta no ar com a velocidade do cursor (zero = só cair).
    pub fn release(&mut self, vx: f32, vy: f32) {
        let speed = (vx * vx + vy * vy).sqrt();
        let cap = if speed > MAX_THROW_SPEED {
            MAX_THROW_SPEED / speed
        } else {
            1.0
        };
        self.vx = vx * cap;
        self.vy = vy * cap;
        self.airborne = true;
        self.target_lean = 0.0;
    }

    /// Pulinho do clique rápido.
    pub fn hop(&mut self, scale: f32) {
        self.release(0.0, -HOP_SPEED * scale / 4.0);
    }

    pub fn step(&mut self, ctx: StepCtx) -> StepOut {
        let dt = ctx.dt.clamp(0.0, 0.05);
        let k = ctx.scale / 4.0;
        let mut out = StepOut::default();

        if self.airborne && !ctx.dragging {
            let (prev_x, prev_y) = (self.x, self.y);
            self.vy += GRAVITY * k * dt;
            self.vx -= self.vx * (1.2 * dt).min(1.0);
            self.x += self.vx * dt;
            self.y += self.vy * dt;

            let min_x = ctx.bounds.left as f32 - ctx.pad_x;
            let max_x = (ctx.bounds.right as f32 - ctx.win_w + ctx.pad_x).max(min_x);
            if self.x < min_x || self.x > max_x {
                let speed = self.vx.abs();
                let inward = if self.x < min_x { 1.0 } else { -1.0 };
                self.x = self.x.clamp(min_x, max_x);
                self.vx = inward * speed * WALL_RESTITUTION;
                if speed > BOUNCE_MIN_SPEED * 0.5 * k {
                    out.wall = Some((speed / (FULL_IMPACT_SPEED * k)).clamp(0.0, 1.0));
                    self.lean_vel += inward * speed.min(1600.0) / 40.0;
                }
            }

            let top = ctx.bounds.top as f32 - ctx.pad_y;
            let floor = ctx.bounds.bottom as f32 - ctx.sole_px;
            if self.y < top && self.vy < 0.0 {
                self.y = top;
                self.vy = -self.vy * BOUNCE_RESTITUTION;
            }
            if self.y >= floor {
                self.y = floor;
                let speed = self.vy.max(0.0);
                // Mais que um passo de gravidade é batida; menos é só apoio.
                if speed > GRAVITY * k * dt * 1.5 {
                    out.impact = Some((speed / (FULL_IMPACT_SPEED * k)).clamp(0.0, 1.0));
                }
                if speed > BOUNCE_MIN_SPEED * k {
                    self.vy = -speed * BOUNCE_RESTITUTION;
                    self.vx *= FLOOR_FRICTION;
                } else {
                    self.vy = 0.0;
                    out.grounded = true;
                    let slow = self.vx.abs() - SLIDE_FRICTION * k * dt;
                    if slow > SLIDE_STOP_SPEED * k {
                        self.vx = slow.copysign(self.vx);
                    } else {
                        self.vx = 0.0;
                        self.airborne = false;
                        out.settled = true;
                    }
                }
            }
            out.moved = (self.x - prev_x).abs() >= 0.25 || (self.y - prev_y).abs() >= 0.25;
            out.active = self.airborne;
            self.target_lean = (-self.vx / 340.0).clamp(-4.0, 4.0);
        }

        // Balanço elástico.
        if ctx.dragging {
            self.target_lean *= (-dt * 7.5).exp();
        }
        let err = self.target_lean - self.lean;
        if err.abs() >= 0.03 || self.lean_vel.abs() >= 0.05 {
            self.lean_vel += (170.0 * err - 12.0 * self.lean_vel) * dt;
            self.lean = (self.lean + self.lean_vel * dt).clamp(-4.6, 4.6);
            out.active = true;
        } else {
            self.lean = self.target_lean;
            self.lean_vel = 0.0;
        }

        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const B: Bounds = Bounds {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    const SOLE: f32 = 164.0;
    const FLOOR: f32 = 1040.0 - SOLE;

    fn step(p: &mut DuckPhysics, dt: f32, dragging: bool) -> StepOut {
        p.step(StepCtx {
            dt,
            dragging,
            bounds: B,
            win_w: 240.0,
            sole_px: SOLE,
            pad_x: 64.0,
            pad_y: 56.0,
            scale: 4.0,
        })
    }

    /// Roda até assentar; devolve quantas batidas no chão houve.
    fn settle(p: &mut DuckPhysics) -> u32 {
        let mut hits = 0;
        for _ in 0..600 {
            let o = step(p, 0.016, false);
            hits += o.impact.is_some() as u32;
            if o.settled {
                return hits;
            }
        }
        panic!("não assentou: y={} vy={}", p.y, p.vy);
    }

    #[test]
    fn release_midair_falls_and_settles_on_floor() {
        let mut p = DuckPhysics::new(500.0, 700.0);
        p.release(0.0, 0.0);
        settle(&mut p);
        assert_eq!(p.y, FLOOR);
        assert!(!p.airborne);
    }

    #[test]
    fn high_drop_bounces_then_settles() {
        let mut p = DuckPhysics::new(500.0, 100.0);
        p.release(0.0, 0.0);
        assert!(settle(&mut p) >= 2);
    }

    #[test]
    fn release_below_floor_snaps_up() {
        let mut p = DuckPhysics::new(500.0, 1000.0);
        p.release(0.0, 0.0);
        assert!(step(&mut p, 0.016, false).settled);
        assert_eq!(p.y, FLOOR);
    }

    #[test]
    fn grab_midair_stops_motion() {
        let mut p = DuckPhysics::new(500.0, 100.0);
        p.release(900.0, 0.0);
        step(&mut p, 0.016, false);
        p.grab();
        let at = (p.x, p.y);
        assert!(!step(&mut p, 0.016, false).moved);
        assert_eq!((p.x, p.y), at);
    }

    #[test]
    fn huge_dt_never_crosses_floor() {
        let mut p = DuckPhysics::new(500.0, FLOOR - 1.0);
        p.release(0.0, 2600.0);
        step(&mut p, 30.0, false);
        assert!(p.y <= FLOOR);
    }

    #[test]
    fn upward_throw_stays_below_top() {
        let mut p = DuckPhysics::new(500.0, 100.0);
        p.release(0.0, -9000.0);
        for _ in 0..30 {
            step(&mut p, 0.016, false);
            assert!(p.y >= -56.0);
        }
    }

    #[test]
    fn strong_throw_stays_inside_side_walls() {
        let mut p = DuckPhysics::new(1600.0, 400.0);
        p.release(2600.0, -300.0);
        for _ in 0..300 {
            step(&mut p, 0.016, false);
            assert!(p.x >= -64.0 && p.x <= 1920.0 - 240.0 + 64.0);
        }
    }

    #[test]
    fn flick_along_the_floor_slides_and_slows_down() {
        let mut p = DuckPhysics::new(500.0, FLOOR);
        p.release(1200.0, 0.0);
        let mut steps = Vec::new();
        for _ in 0..300 {
            let before = p.x;
            let o = step(&mut p, 0.016, false);
            assert_eq!(p.y, FLOOR);
            assert!(o.impact.is_none() && o.grounded);
            steps.push(p.x - before);
            if o.settled {
                break;
            }
        }
        assert!(p.x > 700.0, "parou na hora: {}", p.x);
        assert!(!p.airborne);
        assert!(steps.windows(2).all(|w| w[1] <= w[0] + 0.001), "{steps:?}");
    }

    #[test]
    fn wall_bounce_reaches_the_visible_edge_and_reports_strength() {
        let mut p = DuckPhysics::new(100.0, 400.0);
        p.release(-2000.0, 0.0);
        let mut min_x = p.x;
        let mut hit = None;
        for _ in 0..30 {
            let o = step(&mut p, 0.016, false);
            min_x = min_x.min(p.x);
            hit = hit.or(o.wall);
        }
        assert_eq!(min_x, -64.0);
        assert!(hit.unwrap() > 0.5);
    }

    #[test]
    fn hop_height_grows_with_the_duck() {
        let rise = |scale: f32| {
            let mut p = DuckPhysics::new(500.0, FLOOR);
            p.hop(scale);
            let mut top = p.y;
            for _ in 0..100 {
                p.step(StepCtx {
                    dt: 0.008,
                    dragging: false,
                    bounds: B,
                    win_w: 240.0,
                    sole_px: SOLE,
                    pad_x: 0.0,
                    pad_y: 0.0,
                    scale,
                });
                top = top.min(p.y);
            }
            FLOOR - top
        };
        assert!(rise(6.0) > rise(2.0) * 2.0);
    }

    #[test]
    fn lean_opposes_drag_direction() {
        let mut p = DuckPhysics::new(400.0, 400.0);
        for _ in 0..10 {
            p.drag_step(420.0, 400.0, 18.0, 0.016);
            step(&mut p, 0.016, true);
        }
        assert!(p.lean < -1.0);
    }
}
