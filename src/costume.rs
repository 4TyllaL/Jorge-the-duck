//! O figurino do Modo Padrinho: terno com gravata-borboleta e rosa, chapéu e
//! charuto, vestidos sobre um corpo já desenhado. Quem respira, voa ou se
//! espelha parte do corpo vestido, então a roupa acompanha todas as poses.

use crate::sprite::{stamp, Grid, Pose, SPRITE_W};

const HAT: [&str; 7] = [
    "........OOOO....OOOO........",
    ".......OkkKKOOOOKKKKO.......",
    ".......OkKKKKKKKKKKKO.......",
    ".......ORRRRRRRRRRRRO.......",
    ".OOOOOOOOOOOOOOOOOOOOOOOOOO.",
    "OkkKKKKKKKKKKKKKKKKKKKKKKKKO",
    ".OOOOOOOOOOOOOOOOOOOOOOOOOO.",
];
const HAT_SIDE: [&str; 7] = [
    ".......OOOO.OOOO.......",
    "......OkkKKOKKKKO......",
    "......OkKKKKKKKKO......",
    "......ORRRRRRRRRO......",
    ".OOOOOOOOOOOOOOOOOOOOO.",
    "OkkKKKKKKKKKKKKKKKKKKKO",
    ".OOOOOOOOOOOOOOOOOOOOO.",
];

/// Camisa, lapelas e gravata-borboleta; só aparece por cima do terno.
const SHIRT: [&str; 7] = [
    ".kWOOWWOOWk.",
    ".kWOOOOOOWk.",
    "..kOOWWOOk..",
    "..kWWWWWWk..",
    "...kWWWWk...",
    "....kWWk....",
    ".....kk.....",
];
const SHIRT_SIDE: [&str; 6] = [".OOO..", ".kWW..", ".kWWW.", "..kWWW", "...kWW", "....kW"];
const ROSE: [&str; 2] = ["RR", "RR"];

const CIGAR: [&str; 3] = [".OOOOOOO.", "OCCTCCFAO", ".OOOOOOO."];
const CIGAR_SIDE: [&str; 3] = [".OOOOO.", "OCCTFAO", ".OOOOO."];
/// Fumaça em dois quadros, para subir enquanto ele respira ou anda.
const SMOKE: [[&str; 5]; 2] = [
    [".g..", "..g.", "..g.", ".g..", "...."],
    ["..g.", ".g..", ".g..", "..g.", "..g."],
];

/// A cor do terno no lugar da borracha; o que não é corpo fica como está.
fn cloth(ch: u8) -> u8 {
    match ch {
        b'Y' | b'H' => b'K',
        b'S' => b'k',
        b'D' => b'J',
        other => other,
    }
}

/// A mesma arte (uma asa erguida) com manga.
pub fn sleeve(row: &str) -> String {
    row.bytes().map(|c| char::from(cloth(c))).collect()
}

fn stamp_on_cloth(g: &mut Grid, art: &[&str], x: usize, y: usize) {
    let before = *g;
    stamp(g, art, x, y);
    for (row, old) in g.iter_mut().zip(&before) {
        for (cell, &was) in row.iter_mut().zip(old) {
            if !matches!(was, b'K' | b'k' | b'J') {
                *cell = was;
            }
        }
    }
}

/// Onde cada peça fica num corpo de frente.
struct Fit {
    /// Última linha da aba, logo acima dos olhos.
    brim: usize,
    /// Primeira linha dos ombros.
    shoulders: usize,
    shirt: usize,
    cigar: (usize, usize),
}

/// Veste um dos corpos desenhados à mão: parado, aterrissando ou apertado.
pub fn dress_front(g: &mut Grid, pose: Pose) {
    let fit = match pose {
        Pose::Press1 => Fit {
            brim: 10,
            shoulders: 19,
            shirt: 19,
            cigar: (21, 15),
        },
        Pose::Press2 => Fit {
            brim: 12,
            shoulders: 20,
            shirt: 21,
            cigar: (22, 17),
        },
        Pose::Press3 => Fit {
            brim: 14,
            shoulders: 21,
            shirt: 22,
            cigar: (23, 18),
        },
        Pose::Land => Fit {
            brim: 10,
            shoulders: 19,
            shirt: 20,
            cigar: (21, 16),
        },
        _ => Fit {
            brim: 9,
            shoulders: 19,
            shirt: 19,
            cigar: (21, 15),
        },
    };
    for row in &mut g[fit.shoulders..] {
        row.iter_mut().for_each(|c| *c = cloth(*c));
    }
    if pose == Pose::Press3 {
        // Achatado ao máximo, os ombros sobem ao lado do rosto.
        for x in (0..5).chain(SPRITE_W - 5..SPRITE_W) {
            g[20][x] = cloth(g[20][x]);
        }
    }
    stamp_on_cloth(g, &SHIRT, 12, fit.shirt);
    stamp_on_cloth(g, &ROSE, 24, fit.shirt + 3);
    stamp(g, &CIGAR, fit.cigar.0, fit.cigar.1);
    // O chapéu cobre a testa: o que sobraria para fora dele sai.
    for row in &mut g[..=fit.brim] {
        row.fill(b'.');
    }
    stamp(g, &HAT, 4, fit.brim - 6);
}

/// Veste o perfil virado para a direita.
pub fn dress_side(g: &mut Grid) {
    g[15][..10].iter_mut().for_each(|c| *c = cloth(*c));
    for row in &mut g[16..] {
        row.iter_mut().for_each(|c| *c = cloth(*c));
    }
    stamp_on_cloth(g, &SHIRT_SIDE, 22, 16);
    stamp_on_cloth(g, &ROSE, 20, 18);
    stamp(g, &CIGAR_SIDE, 29, 13);
    for row in &mut g[..=6] {
        row.fill(b'.');
    }
    stamp(g, &HAT_SIDE, 9, 0);
}

pub fn smoke(g: &mut Grid, frame: usize, x: usize, y: usize) {
    stamp(g, &SMOKE[frame % SMOKE.len()], x, y);
}

#[cfg(test)]
mod tests {
    use crate::sprite::{compose, compose_dressed, Face, Grid, Pose, SPRITE_W};
    use Pose::*;

    const ALL: [Pose; 16] = [
        Stand, Breathe, Press1, Press2, Press3, Grabbed, HangA, HangB, Fall, Land, WalkA, WalkB,
        WalkLeftA, WalkLeftB, SleepA, SleepB,
    ];

    fn count(g: &Grid, wanted: &[u8]) -> usize {
        g.iter().flatten().filter(|c| wanted.contains(c)).count()
    }

    #[test]
    fn every_pose_wears_the_suit_hat_and_cigar() {
        for pose in ALL {
            let g = compose_dressed(pose, Face::Normal, true);
            assert!(count(&g, b"K") > 60, "{pose:?} sem terno");
            assert!(count(&g, b"W") > 6, "{pose:?} sem camisa");
            assert!(count(&g, b"C") >= 2, "{pose:?} sem charuto");
            // A fita do chapéu está inteira, na metade de cima.
            assert!(
                g[..14].iter().any(|row| count(&[*row; 32], b"R") >= 9 * 32),
                "{pose:?} sem chapéu"
            );
        }
    }

    #[test]
    fn the_hat_does_not_hide_the_eyes() {
        for pose in [Stand, Land, HangA, WalkA] {
            let eyes = |g: &Grid| count(g, b"E");
            assert_eq!(
                eyes(&compose_dressed(pose, Face::Normal, true)),
                eyes(&compose(pose, Face::Normal)),
                "{pose:?}"
            );
        }
    }

    #[test]
    fn walking_left_mirrors_the_dressed_profile() {
        for (right, left) in [(WalkA, WalkLeftA), (WalkB, WalkLeftB)] {
            let mut g = compose_dressed(right, Face::Normal, true);
            g.iter_mut().for_each(|row| row.reverse());
            assert!(g == compose_dressed(left, Face::Normal, true));
        }
    }

    #[test]
    fn undressed_duck_has_no_costume_pixels() {
        for pose in ALL {
            assert_eq!(count(&compose(pose, Face::Normal), b"KkJRCFAg"), 0);
        }
    }

    #[test]
    fn write_costume_sheet() {
        use crate::sprite::{palette_color, write_bmp_24, SPRITE_H};
        let (scale, pad, cols) = (6usize, 12usize, 6usize);
        let (tw, th) = (SPRITE_W * scale, SPRITE_H * scale);
        let rows = ALL.len().div_ceil(cols);
        let (w, h) = (cols * (tw + pad) + pad, rows * (th + pad) + pad);
        let mut rgba = vec![60u8; w * h * 4];
        for (i, pose) in ALL.into_iter().enumerate() {
            let face = match pose {
                SleepA | SleepB => Face::Blink,
                Fall | Grabbed => Face::Startled,
                HangB => Face::Angry,
                _ => Face::Normal,
            };
            let grid = compose_dressed(pose, face, true);
            let (ox, oy) = (pad + (i % cols) * (tw + pad), pad + (i / cols) * (th + pad));
            for (y, x) in (0..th).flat_map(|y| (0..tw).map(move |x| (y, x))) {
                let [r, g, b, a] = palette_color(grid[y / scale][x / scale]);
                let at = ((oy + y) * w + ox + x) * 4;
                for (k, c) in [r, g, b].into_iter().enumerate() {
                    let a = u32::from(a);
                    rgba[at + k] = ((u32::from(c) * a + 150 * (255 - a)) / 255) as u8;
                }
            }
        }
        std::fs::create_dir_all("target").unwrap();
        write_bmp_24(std::path::Path::new("target/costume.bmp"), w, h, &rgba);
    }
}
