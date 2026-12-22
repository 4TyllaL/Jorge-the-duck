//! O que o pato faz sozinho: olhar, sentar, cochilar e passear pela barra de
//! tarefas. Só decide posição horizontal e pose. Zero Win32 — testável.

use crate::config::Behavior;
use crate::sprite::{Face, Pose};

/// Pixels lógicos a 96 DPI por segundo: passinhos calmos.
const WALK_SPEED: f32 = 45.0;
/// Sem ninguém mexer nele por este tempo, ele cochila.
const NAP_AFTER_SECS: f32 = 300.0;
const NAP_SECS: f32 = 90.0;
const STEP_SECS: f32 = 0.22;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Act {
    Rest { left: f32 },
    Look { left: f32 },
    Sit { left: f32 },
    Nap { left: f32 },
    Walk { to: f32, then: Then },
}

/// O que fazer ao chegar.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Then {
    Rest,
    /// Olha em volta e volta para o lugar.
    LookAndReturn,
}

/// O ponteiro está em cima do corpo (`esquerda, topo, direita, base`)? Só aí o
/// passeio espera: digitar ou clicar em outro lugar não o segura.
pub fn cursor_on_duck(cursor: (i32, i32), body: (i32, i32, i32, i32)) -> bool {
    let (x, y) = cursor;
    x >= body.0 && x < body.2 && y >= body.1 && y < body.3
}

#[derive(Debug, Clone)]
pub struct Roam {
    act: Act,
    /// Canto esquerdo onde o usuário deixou o pato.
    home: f32,
    returning: bool,
    /// Indignado (jogado longe ou apertado demais).
    cross: bool,
    moving: bool,
    facing: f32,
    clock: f32,
    since_touch: f32,
    seed: u32,
}

impl Roam {
    pub fn new(home: f32, seed: u32) -> Self {
        Self {
            act: Act::Rest { left: 12.0 },
            home,
            returning: false,
            cross: false,
            moving: false,
            facing: 0.0,
            clock: 0.0,
            since_touch: 0.0,
            seed: seed.max(1),
        }
    }

    pub fn home(&self) -> f32 {
        self.home
    }

    /// O usuário colocou o pato aqui.
    pub fn set_home(&mut self, x: f32) {
        self.home = x;
        self.interrupt();
    }

    /// Clique, arrasto ou comando: para tudo na hora.
    pub fn interrupt(&mut self) {
        self.act = Act::Rest { left: 8.0 };
        self.returning = false;
        self.cross = false;
        self.moving = false;
        self.since_touch = 0.0;
    }

    /// Jogado longe: volta andando, indignado.
    pub fn go_home(&mut self) {
        self.act = Act::Walk {
            to: self.home,
            then: Then::Rest,
        };
        self.returning = true;
        self.cross = true;
    }

    /// Apertado demais: sai andando, irritado, para o lado com mais espaço.
    pub fn storm_off(&mut self, x: f32, min_x: f32, max_x: f32, k: f32) {
        let dir = if x - min_x > max_x - x { -1.0 } else { 1.0 };
        let to = (x + dir * 180.0 * k).clamp(min_x, max_x.max(min_x));
        self.act = Act::Walk {
            to,
            then: Then::Rest,
        };
        self.cross = true;
    }

    pub fn walking(&self) -> bool {
        matches!(self.act, Act::Walk { .. })
    }

    fn rand(&mut self, lo: f32, hi: f32) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        lo + (hi - lo) * ((self.seed >> 16) & 0xFFFF) as f32 / 65535.0
    }

    /// Próxima coisa a fazer depois de um descanso.
    fn choose(&mut self, min_x: f32, max_x: f32, mode: Behavior, k: f32) -> Act {
        if self.since_touch >= NAP_AFTER_SECS {
            self.since_touch = 0.0;
            return Act::Nap { left: NAP_SECS };
        }
        let walk_chance = match mode {
            Behavior::Statue => 0.0,
            Behavior::Walker => 0.5,
            Behavior::Explorer => 0.7,
        };
        if self.rand(0.0, 1.0) >= walk_chance {
            return if self.rand(0.0, 1.0) < 0.6 {
                Act::Look { left: 3.0 }
            } else {
                Act::Sit { left: 7.0 }
            };
        }
        self.returning = false;
        if mode == Behavior::Explorer {
            let to = self.rand(min_x, max_x);
            return Act::Walk {
                to,
                then: Then::Rest,
            };
        }
        let far = self.rand(60.0, 160.0) * k;
        let dir = if self.rand(0.0, 1.0) < 0.5 { -1.0 } else { 1.0 };
        let mut to = self.home + dir * far;
        // Borda da tela: dá meia-volta.
        if to < min_x || to > max_x {
            to = self.home - dir * far;
        }
        Act::Walk {
            to: to.clamp(min_x, max_x.max(min_x)),
            then: Then::LookAndReturn,
        }
    }

    /// Avança `dt` segundos com o pato em `x` e devolve o novo `x`.
    /// `can_walk = false` (ponteiro em cima dele) segura os passos.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        dt: f32,
        x: f32,
        min_x: f32,
        max_x: f32,
        mode: Behavior,
        k: f32,
        can_walk: bool,
    ) -> f32 {
        let dt = dt.clamp(0.0, 1.0);
        self.clock += dt;
        self.since_touch += dt;
        self.moving = false;
        if mode == Behavior::Statue && self.walking() {
            self.act = Act::Rest { left: 8.0 };
        }
        match self.act {
            Act::Walk { to, then } => {
                if !can_walk {
                    return x;
                }
                let to = to.clamp(min_x, max_x.max(min_x));
                let step = WALK_SPEED * k * dt.min(0.1);
                self.facing = if to >= x { 1.0 } else { -1.0 };
                if (to - x).abs() > step {
                    self.moving = true;
                    return x + self.facing * step;
                }
                match then {
                    Then::Rest => {
                        self.cross = false;
                        self.returning = false;
                        self.act = Act::Rest {
                            left: self.pause(mode),
                        };
                    }
                    Then::LookAndReturn => {
                        self.returning = true;
                        self.act = Act::Look { left: 3.0 };
                    }
                }
                return to;
            }
            Act::Rest { left } if left > dt => self.act = Act::Rest { left: left - dt },
            Act::Rest { .. } => self.act = self.choose(min_x, max_x, mode, k),
            Act::Look { left } if left > dt => self.act = Act::Look { left: left - dt },
            Act::Sit { left } if left > dt => self.act = Act::Sit { left: left - dt },
            Act::Nap { left } if left > dt => self.act = Act::Nap { left: left - dt },
            Act::Look { .. } if self.returning => {
                self.act = Act::Walk {
                    to: self.home,
                    then: Then::Rest,
                };
            }
            Act::Look { .. } | Act::Sit { .. } | Act::Nap { .. } => {
                self.act = Act::Rest {
                    left: self.pause(mode),
                };
            }
        }
        x
    }

    fn pause(&mut self, mode: Behavior) -> f32 {
        match mode {
            Behavior::Explorer => self.rand(8.0, 20.0),
            _ => self.rand(20.0, 45.0),
        }
    }

    /// Pose e cara que o passeio pede agora; `None` = idle normal.
    pub fn look(&self) -> Option<(Pose, Option<Face>)> {
        match self.act {
            Act::Rest { .. } => None,
            Act::Walk { .. } => {
                // Parado no meio do caminho (ponteiro nele), olha de frente.
                let first = ((self.clock / STEP_SECS) as u32).is_multiple_of(2);
                let pose = match (self.moving, self.facing < 0.0, first) {
                    (false, _, _) => Pose::Stand,
                    (true, false, true) => Pose::WalkA,
                    (true, false, false) => Pose::WalkB,
                    (true, true, true) => Pose::WalkLeftA,
                    (true, true, false) => Pose::WalkLeftB,
                };
                let face = if self.cross {
                    Face::Angry
                } else {
                    Face::Normal
                };
                Some((pose, Some(face)))
            }
            Act::Look { left } => {
                let face = if left > 1.5 {
                    Face::LookLeft
                } else {
                    Face::LookRight
                };
                Some((Pose::Stand, Some(face)))
            }
            Act::Sit { .. } => Some((Pose::Land, None)),
            Act::Nap { .. } => {
                let pose = if ((self.clock / 0.9) as u32).is_multiple_of(2) {
                    Pose::SleepA
                } else {
                    Pose::SleepB
                };
                Some((pose, Some(Face::Blink)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: f32 = 0.0;
    const MAX: f32 = 1600.0;

    /// Roda `secs` segundos; devolve o menor e o maior `x` visitados e o final.
    fn run(r: &mut Roam, mut x: f32, mode: Behavior, secs: f32) -> (f32, f32, f32) {
        let (mut lo, mut hi) = (x, x);
        for _ in 0..(secs * 20.0) as u32 {
            x = r.tick(0.05, x, MIN, MAX, mode, 1.0, true);
            lo = lo.min(x);
            hi = hi.max(x);
        }
        (lo, hi, x)
    }

    #[test]
    fn statue_never_moves() {
        let mut r = Roam::new(800.0, 7);
        let (lo, hi, _) = run(&mut r, 800.0, Behavior::Statue, 1200.0);
        assert_eq!((lo, hi), (800.0, 800.0));
    }

    #[test]
    fn walker_strolls_nearby_and_comes_back() {
        let mut r = Roam::new(800.0, 7);
        let mut x = 800.0;
        let (mut left_home, mut came_back) = (false, false);
        for _ in 0..20_000 {
            x = r.tick(0.05, x, MIN, MAX, Behavior::Walker, 1.0, true);
            assert!((x - 800.0).abs() <= 161.0, "foi longe: {x}");
            left_home |= (x - 800.0).abs() > 30.0;
            came_back |= left_home && x == 800.0;
        }
        assert!(left_home && came_back);
    }

    #[test]
    fn walker_turns_around_at_the_screen_edge() {
        let mut r = Roam::new(MAX, 3);
        let (lo, hi, _) = run(&mut r, MAX, Behavior::Walker, 900.0);
        assert!(hi <= MAX && lo < MAX);
    }

    #[test]
    fn explorer_goes_far_but_stays_on_the_screen() {
        let mut r = Roam::new(800.0, 11);
        let (lo, hi, _) = run(&mut r, 800.0, Behavior::Explorer, 900.0);
        assert!(lo >= MIN && hi <= MAX);
        assert!(hi - lo > 400.0);
    }

    #[test]
    fn only_a_pointer_on_the_duck_holds_it() {
        let body = (100, 200, 164, 264);
        assert!(cursor_on_duck((130, 230), body));
        assert!(!cursor_on_duck((99, 230), body));
        assert!(!cursor_on_duck((164, 230), body));
        assert!(!cursor_on_duck((900, 40), body));
    }

    #[test]
    fn held_still_it_does_not_step() {
        let mut r = Roam::new(100.0, 1);
        r.go_home();
        assert_eq!(
            r.tick(0.05, 500.0, MIN, MAX, Behavior::Walker, 1.0, false),
            500.0
        );
    }

    #[test]
    fn touch_stops_the_walk() {
        let mut r = Roam::new(100.0, 1);
        r.go_home();
        let x = r.tick(0.05, 500.0, MIN, MAX, Behavior::Walker, 1.0, true);
        assert!(x < 500.0);
        r.interrupt();
        assert_eq!(r.tick(0.05, x, MIN, MAX, Behavior::Walker, 1.0, true), x);
        assert_eq!(r.look(), None);
    }

    #[test]
    fn thrown_far_it_walks_back_cross() {
        let mut r = Roam::new(100.0, 1);
        r.go_home();
        r.tick(0.05, 900.0, MIN, MAX, Behavior::Walker, 1.0, true);
        assert_eq!(r.look().unwrap().1, Some(Face::Angry));
        let (_, _, x) = run(&mut r, 900.0, Behavior::Walker, 19.0);
        assert_eq!(x, 100.0);
    }

    #[test]
    fn it_turns_to_the_side_it_walks() {
        let step = |home: f32| {
            let mut r = Roam::new(home, 1);
            r.go_home();
            r.tick(0.05, 500.0, MIN, MAX, Behavior::Walker, 1.0, true);
            r.look().unwrap().0
        };
        assert!(matches!(step(900.0), Pose::WalkA | Pose::WalkB));
        assert!(matches!(step(100.0), Pose::WalkLeftA | Pose::WalkLeftB));
    }

    #[test]
    fn storms_off_toward_the_roomier_side() {
        let mut r = Roam::new(1500.0, 1);
        r.storm_off(1500.0, MIN, MAX, 1.0);
        assert!(r.tick(0.05, 1500.0, MIN, MAX, Behavior::Walker, 1.0, true) < 1500.0);
    }

    #[test]
    fn naps_after_a_long_time_alone() {
        let mut r = Roam::new(800.0, 5);
        let mut x = 800.0;
        let napped = (0..12_000).any(|_| {
            x = r.tick(0.05, x, MIN, MAX, Behavior::Statue, 1.0, true);
            matches!(r.look(), Some((Pose::SleepA | Pose::SleepB, _)))
        });
        assert!(napped);
    }
}
