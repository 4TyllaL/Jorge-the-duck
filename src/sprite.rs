//! Hand-crafted pixel-art sprite sheet for Jorge the Duck.
//!
//! Logical grid is 36x32 (wider than 32x32 so horizontal squash during squeeze
//! and lean frames during dragging NEVER clip or distort the uniform 1px outline).
//! Zero floating-point resampling is used anywhere.

use crate::costume;

pub const SPRITE_W: usize = 36;
pub const SPRITE_H: usize = 32;

/// Cohesive 16-bit rubber-duck palette (BGRA premultiplied helpers below).
/// Returned value is straight RGBA `[r, g, b, a]`.
pub fn palette_color(ch: u8) -> [u8; 4] {
    match ch {
        b'.' => [0, 0, 0, 0],         // Transparent
        b'O' => [59, 35, 20, 255],    // Uniform warm espresso outline (#3B2314)
        b'H' => [255, 244, 172, 255], // Cream top highlight (#FFF4AC)
        b'Y' => [255, 212, 59, 255],  // Primary rubber duck yellow (#FFD43B)
        b'S' => [232, 168, 30, 255],  // Golden mid-shadow (#E8A81E)
        b'D' => [194, 126, 18, 255],  // Deep amber shadow (#C27E12)
        b'T' => [255, 190, 102, 255], // Beak top highlight (#FFBE66)
        b'B' => [255, 140, 36, 255],  // Bright orange beak (#FF8C24)
        b'b' => [212, 91, 18, 255],   // Beak underside / seam (#D45B12)
        b'M' => [118, 38, 24, 255],   // Open mouth interior (#762618)
        b'P' => [255, 178, 154, 255], // Soft cheek blush (#FFB29A)
        b'E' => [36, 23, 18, 255],    // Deep eye pupil (#241712)
        b'W' => [255, 255, 255, 255], // 1px eye specular glint (#FFFFFF)
        b'G' => [28, 20, 16, 44],     // Soft ground shadow
        // Modo Padrinho.
        b'K' => [58, 57, 70, 255],    // Terno e chapéu
        b'k' => [92, 91, 108, 255],   // Lapela e brilho do tecido
        b'J' => [38, 37, 47, 255],    // Dobra escura do terno
        b'R' => [196, 36, 48, 255],   // Fita do chapéu e rosa
        b'C' => [134, 82, 40, 255],   // Charuto
        b'F' => [255, 92, 32, 255],   // Brasa
        b'A' => [206, 204, 200, 255], // Cinza
        b'g' => [226, 226, 226, 170], // Fumaça
        _ => [0, 0, 0, 0],
    }
}

// ---------------------------------------------------------------------------
// Base character: 36x32, strictly symmetrical around cols 17 | 18.
// Classic front-facing rubber duck: wider flat orange bill, clear neck collar,
// rounder head, wider flat-bottomed bath-toy body.
// ---------------------------------------------------------------------------

pub const IDLE_FRAME: [&str; SPRITE_H] = [
    "....................................", // 00
    "....................................", // 01
    "....................................", // 02
    "....................................", // 03
    "..............OOOOOOOO..............", // 04 rounded rubber-duck crown
    "...........OOOYYHHHHYYOOO...........", // 05
    ".........OOYYYYHHHHHHYYYYOO.........", // 06
    "........OYYYHHHYYYYYYYYYYYYO........", // 07
    ".......OYYHHYYYYYYYYYYYYYYYYO.......", // 08
    ".......OYYHYYYYYYYYYYYYYYYYYO.......", // 09
    "......OYYYYYYYYYYYYYYYYYYYYYYO......", // 10
    "......OYYYYYWEYYYYYYYYWEYYYYYO......", // 11 eyes (top-left glint)
    "......OYYYYYEEYYYYYYYYEEYYYYYO......", // 12
    "......OYYYYYEEYOOOOOOYEEYYYYYO......", // 13 wider flat duck bill top
    "......OYYYYYYYOTTTTTTOYYYYYYYO......", // 14 bill upper highlight (8px wide!)
    "......OYYPPYYOBBBBBBBBOYYPPYYO......", // 15 wide horizontal orange bill
    ".......OSYYYYObbbbbbbbOYYYYSO.......", // 16 flat bill lower seam
    "........OOSYYYOOOOOOOOYYYSOO........", // 17 crisp neck collar under bill
    ".........OOSSSSSSSSSSSSSSOO.........", // 18 distinct rubber-duck neck pinch!
    ".......OOYYOYYYYYYYYYYYYOYYOO.......", // 19 wider bath-toy shoulders
    ".....OOYYYYOSYYYYYYYYYYSOYYYYOO.....", // 20
    "....OYYYYYYYSYYYYYYYYYYYSYYYYYYO....", // 21 plump wide duck body
    "....OYYSSYYYSYYYYYYYYYYYSYYSSYYO....", // 22 tucked rubber-duck side wings
    "....OYYSSYYYYYYYYYYYYYYYYYYSSYYO....", // 23
    "....OYYDSYYYYYYYYYYYYYYYYYYSDYYO....", // 24
    "....OYYDSYYYYYYYYYYYYYYYYYYSDYYO....", // 25
    ".....ODDSYYYYYYYYYYYYYYYYYYSDDO.....", // 26
    "......ODDSSYYYYYYYYYYYYYYSSDDO......", // 27 warm belly curve
    ".......OODDDSSSSSSSSSSSSDDDOO.......", // 28 deep bath-toy base shadow
    ".........OOOOOOOOOOOOOOOOOO.........", // 29 wide flat rubber base
    ".......GGGGGGGGGGGGGGGGGGGGGG.......", // 30 soft ground shadow
    "....................................", // 31
];

/// Hand-crafted Squeeze1 (immediate tactile compression: wider flat bill,
/// clear neck pinch, startled eyes, slightly open mouth).
pub const SQUEEZE1_FRAME: [&str; SPRITE_H] = [
    "....................................", // 00
    "....................................", // 01
    "....................................", // 02
    "....................................", // 03
    "....................................", // 04
    "....................................", // 05
    ".............OOOOOOOOOO.............", // 06 compressed crown
    "..........OOOYYHHHHHHYYOOO..........", // 07
    "........OOYYYYHHHHHHHHYYYYOO........", // 08
    ".......OYYHHHYYYYYYYYYYYYYYYO.......", // 09
    "......OYYHYYYYYYYYYYYYYYYYYYYO......", // 10
    ".....OYYYYYOOYYYYYYYYYYOOYYYYYO.....", // 11 startled eyes
    ".....OYYYYOWWEYYYYYYYYOWWEYYYYO.....", // 12
    ".....OYYYYOEEEYOOOOOOYOEEEYYYYO.....", // 13 wider flat bill top
    ".....OYYYYYYYYOTTTTTTTOYYYYYYYO.....", // 14
    ".....OYYPPYYYOBBBBBBBBOYYYPPYYO.....", // 15 wide orange bill
    "......OSYYYYYOMMMMMMMMOYYYYYSO......", // 16 surprised open mouth
    ".......OOSYYYYObbbbbbOYYYYSOO.......", // 17
    "........OOSSSSOOOOOOOOSSSSOO........", // 18 pinched neck
    "......OOYYOYYYYYYYYYYYYYYOYYOO......", // 19 wider shoulders
    "....OOYYYYOSYYYYYYYYYYYYSOYYYYOO....", // 20
    "...OYYYYYYYSYYYYYYYYYYYYYSYYYYYYO...", // 21 squished plump sides
    "...OYYSSYYYSYYYYYYYYYYYYYSYYSSYYO...", // 22
    "...OYYSSYYYYYYYYYYYYYYYYYYYYSSYYO...", // 23
    "...OYYDSYYYYYYYYYYYYYYYYYYYYSDYYO...", // 24
    "....ODDSYYYYYYYYYYYYYYYYYYYYSDDO....", // 25
    ".....ODDSSYYYYYYYYYYYYYYYYSSDDO.....", // 26
    "......OODDDSSSSSSSSSSSSSSDDDOO......", // 27
    ".......OODDDDDDDDDDDDDDDDDDOO.......", // 28
    ".........OOOOOOOOOOOOOOOOOO.........", // 29 wide rubber base
    "......GGGGGGGGGGGGGGGGGGGGGGGG......", // 30 wider shadow
    "....................................", // 31
];

/// Hand-crafted Squeeze2 (max hold pancake: ultra-wide flat shouting bill,
/// > < tight squint eyes, uniform 1px espresso outline).
pub const SQUEEZE2_FRAME: [&str; SPRITE_H] = [
    "....................................", // 00
    "....................................", // 01
    "....................................", // 02
    "....................................", // 03
    "....................................", // 04
    "....................................", // 05
    "....................................", // 06
    "....................................", // 07
    "....................................", // 08
    "....................................", // 09
    "............OOOOOOOOOOOO............", // 10 flat pancaked crown
    "........OOOOYYHHHHHHHHYYOOOO........", // 11
    "......OOYYYYHHHHHHHHHHHHYYYYOO......", // 12
    ".....OYYHHHYYYYYYYYYYYYYYYYYYYO.....", // 13
    "....OYYHYYYYYYYYYYYYYYYYYYYYYYYO....", // 14
    "...OYYYYOOYYYYYYYYYYYYYYYYOOYYYYO...", // 15 > < tight squint top
    "...OYYYYYYOOYYOOOOOOOOYYOOYYYYYYO...", // 16 > < mid + wide bill top
    "...OYYYYOOYYYOTTTTTTTTOYYYOOYYYYO...", // 17 > < bottom + bill highlight
    "...OYYPPYYYYOBBBBBBBBBBOYYYYPPYYO...", // 18 wide horizontal bill
    "...OSYYYYYYYOMMMMMMMMMMOYYYYYYYSO...", // 19 wide open shouting bill
    "..OYYOSYYYYYYOOOOOOOOOOYYYYYYSOYYO..", // 20 lower bill rim
    ".OYYYYOSYYYYYYYYYYYYYYYYYYYYSOYYYYO.", // 21 squashed shoulders
    ".OYYSSYSYYYYYYYYYYYYYYYYYYYYYSYSSYO.", // 22 wide pancaked body
    ".OYYSSYYYYYYYYYYYYYYYYYYYYYYYYSSYYO.", // 23
    ".OYYDSYYYYYYYYYYYYYYYYYYYYYYYYSDYYO.", // 24
    "..ODDSYYYYYYYYYYYYYYYYYYYYYYYYSDDO..", // 25
    "...ODDSSYYYYYYYYYYYYYYYYYYYYSSDDO...", // 26
    "....OODDDSSSSSSSSSSSSSSSSSSDDDOO....", // 27
    ".....OODDDDDDDDDDDDDDDDDDDDDDOO.....", // 28
    ".......OOOOOOOOOOOOOOOOOOOOOO.......", // 29 wide rubber base
    "....GGGGGGGGGGGGGGGGGGGGGGGGGGGG....", // 30 wide shadow
    "....................................", // 31
];

/// Hand-crafted Land (gentle 1px cushion squash on release / drop landing).
pub const LAND_FRAME: [&str; SPRITE_H] = [
    "....................................", // 00
    "....................................", // 01
    "....................................", // 02
    "....................................", // 03
    "....................................", // 04
    "..............OOOOOOOO..............", // 05 lowered 1px
    "...........OOOYYHHHHYYOOO...........", // 06
    ".........OOYYYYHHHHHHYYYYOO.........", // 07
    "........OYYYHHHYYYYYYYYYYYYO........", // 08
    ".......OYYHHYYYYYYYYYYYYYYYYO.......", // 09
    ".......OYYHYYYYYYYYYYYYYYYYYO.......", // 10
    "......OYYYYYYYYYYYYYYYYYYYYYYO......", // 11
    "......OYYYYYWEYYYYYYYYWEYYYYYO......", // 12
    "......OYYYYYEEYYYYYYYYEEYYYYYO......", // 13
    "......OYYYYYEEYOOOOOOYEEYYYYYO......", // 14
    "......OYYYYYYYOTTTTTTOYYYYYYYO......", // 15
    "......OYYPPYYOBBBBBBBBOYYPPYYO......", // 16
    ".......OSYYYYObbbbbbbbOYYYYSO.......", // 17
    "........OOSYYYOOOOOOOOYYYSOO........", // 18
    "......OOYYOSSSSSSSSSSSSSSOYYOO......", // 19
    "....OOYYYYOSYYYYYYYYYYYYSOYYYYOO....", // 20 slight 1px wider cushion
    "...OYYYYYYYSYYYYYYYYYYYYYSYYYYYYO...", // 21
    "...OYYSSYYYSYYYYYYYYYYYYYSYYSSYYO...", // 22
    "...OYYSSYYYYYYYYYYYYYYYYYYYYSSYYO...", // 23
    "...OYYDSYYYYYYYYYYYYYYYYYYYYSDYYO...", // 24
    "....ODDSYYYYYYYYYYYYYYYYYYYYSDDO....", // 25
    ".....ODDSSYYYYYYYYYYYYYYYYSSDDO.....", // 26
    "......OODDDSSSSSSSSSSSSSSDDDOO......", // 27
    ".......OODDDDDDDDDDDDDDDDDDOO.......", // 28
    "........OOOOOOOOOOOOOOOOOOOO........", // 29 slightly wider flat base
    "......GGGGGGGGGGGGGGGGGGGGGGGG......", // 30
    "....................................", // 31
];

// ---------------------------------------------------------------------------
// Poses (corpo) + caras (expressão).
// ---------------------------------------------------------------------------

pub type Grid = [[u8; SPRITE_W]; SPRITE_H];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pose {
    Stand,
    Breathe,
    Press1,
    Press2,
    Press3,
    Grabbed,
    HangA,
    HangB,
    Fall,
    Land,
    WalkA,
    WalkB,
    WalkLeftA,
    WalkLeftB,
    SleepA,
    SleepB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Normal,
    Blink,
    Curious,
    Annoyed,
    Angry,
    Exhausted,
    Startled,
    LookLeft,
    LookRight,
}

/// Aperto intermediário entre `SQUEEZE1_FRAME` e `SQUEEZE2_FRAME`.
const PRESS2_ROWS: [&str; SPRITE_H] = [
    "....................................", // 00
    "....................................", // 01
    "....................................", // 02
    "....................................", // 03
    "....................................", // 04
    "....................................", // 05
    "....................................", // 06
    "....................................", // 07
    "............OOOOOOOOOOOO............", // 08
    ".........OOOYYHHHHHHHHYYOOO.........", // 09
    ".......OOYYYYHHHHHHHHHHYYYYOO.......", // 10
    "......OYYHHHYYYYYYYYYYYYYYYYYO......", // 11
    ".....OYYHYYYYYYYYYYYYYYYYYYYYYO.....", // 12
    "....OYYYYYOOYYYYYYYYYYYYOOYYYYYO....", // 13
    "....OYYYYYYYOOYYYYYYYYOOYYYYYYYO....", // 14
    "....OYYYYYOOYYOOOOOOOOYYOOYYYYYO....", // 15
    "....OYYPPYYYYOTTTTTTTTOYYYYPPYYO....", // 16
    "....OYYPPYYYYOBBBBBBBBOYYYYPPYYO....", // 17
    ".....OSYYYYYYOMMMMMMMMOYYYYYYSO.....", // 18
    "......OOSYYYYYObbbbbbOYYYYYSOO......", // 19
    "....OOYYOSSSSSOOOOOOOOSSSSSOYYOO....", // 20
    "..OOYYYYYOSYYYYYYYYYYYYYYSOYYYYYOO..", // 21
    "..OYYSSYYYSYYYYYYYYYYYYYYSYYYSSYYO..", // 22
    "..OYYSSYYYYYYYYYYYYYYYYYYYYYYSSYYO..", // 23
    "..OYYDSYYYYYYYYYYYYYYYYYYYYYYSDYYO..", // 24
    "...ODDSYYYYYYYYYYYYYYYYYYYYYYSDDO...", // 25
    "....ODDSSYYYYYYYYYYYYYYYYYYSSDDO....", // 26
    ".....OODDDSSSSSSSSSSSSSSSSDDDOO.....", // 27
    "......OODDDDDDDDDDDDDDDDDDDDOO......", // 28
    "........OOOOOOOOOOOOOOOOOOOO........", // 29
    ".....GGGGGGGGGGGGGGGGGGGGGGGGGG.....", // 30
    "....................................", // 31
];

/// De perfil, andando para a direita; a esquerda é o espelho.
const SIDE_ROWS: [&str; SPRITE_H] = [
    "....................................", // 00
    "....................................", // 01
    ".................OOOOOOOO...........", // 02
    "................OHHHHHYYYO..........", // 03
    "...............OHHHHHHHYYYO.........", // 04
    "..............OHHHHHHHHHYYYO........", // 05
    ".............OYYHHHHHHYYYYYYO.......", // 06
    ".............OYYYYYYYYWEYYYYO.......", // 07
    ".............OYYYYYYYYEEYYYYO.......", // 08
    ".............OYYYYYYYYEEYYYYO.......", // 09
    ".............OYYYYYYYYYYYYOOOOO.....", // 10
    ".............OYYYYYYYYYYYYOTTTTOO...", // 11
    ".............OYYYYYYYPPYYYOBBBBBBO..", // 12
    "..............OYYYYYYYYYYYObbbbbOO..", // 13
    "....OO........OYYYYYYYYYYYOOOOOO....", // 14
    "....OYOO..OOOOYYYYYYYYYYYYYO........", // 15
    "....OYYYOOYYYYYSSSSSSSSSSSYO........", // 16
    ".....OYYYYYYYYYYYYYYYYYYYYYO........", // 17
    ".....OYYYYYYYYYYYYYYYYYYYYYYO.......", // 18
    ".....OYYYYYYYYYYYYYYYYYYYYYYYO......", // 19
    ".....OYYYYYYYYYYYYYYYYYYYYYYYO......", // 20
    ".....OYYYYDYYYYYYYYYYDYYYYYYYO......", // 21
    "......OYYYDDSSSSSSSSDDYYYYYYO.......", // 22
    "......OOYYYYDDDDDDDDYYYYYYYOO.......", // 23
    "........OSSSSSSSSSSSSSSSSSO.........", // 24
    ".........OOODDDDDDDDDDDOOO..........", // 25
    "............OOOOOOOOOOO.............", // 26
    "....................................", // 27
    "....................................", // 28
    "....................................", // 29
    "....................................", // 30
    "....................................", // 31
];
const FOOT_SIDE: [&str; 4] = ["OBBO..", "OBBBBO", "ObbbbO", "OOOOOO"];

const FOOT_LONG: [&str; 5] = [".OBBO.", ".OBBO.", "OBBBBO", "ObBbBO", "OOOOOO"];
const FOOT_SHORT: [&str; 4] = [".OBBO.", "OBBBBO", "ObBbBO", "OOOOOO"];

/// Asa esquerda erguida; a direita é o espelho.
const WING_UP: [&str; 6] = [
    ".OO.....", "OYYO....", "OYYYO...", ".OSYYO..", "..OSYYO.", "...OSSYO",
];

pub(crate) fn stamp(g: &mut Grid, art: &[&str], x: usize, y: usize) {
    for (dy, row) in art.iter().enumerate() {
        for (dx, c) in row.bytes().enumerate() {
            if c != b'.' && y + dy < SPRITE_H && x + dx < SPRITE_W {
                g[y + dy][x + dx] = c;
            }
        }
    }
}

/// Desenha a expressão sobre um corpo cujo rosto está `dy` linhas abaixo do Idle.
fn apply_face(g: &mut Grid, face: Face, dy: usize) {
    if face == Face::Normal {
        return;
    }
    let mut put = |x: usize, y: usize, c: u8| g[y + dy][x] = c;
    for y in 10..=13 {
        for x in [11usize, 12, 13, 22, 23, 24] {
            put(x, y, b'Y');
        }
    }
    let eyes = [12usize, 13, 22, 23];
    match face {
        Face::Normal => {}
        Face::Blink => eyes.iter().for_each(|&x| put(x, 12, b'O')),
        Face::Curious => {
            for x in [12usize, 22] {
                put(x, 10, b'W');
                put(x + 1, 10, b'E');
                for y in 11..=13 {
                    put(x, y, b'E');
                    put(x + 1, y, b'E');
                }
            }
            (15..=20).for_each(|x| put(x, 16, b'M'));
        }
        Face::Annoyed => {
            [11usize, 12, 13, 22, 23, 24]
                .iter()
                .for_each(|&x| put(x, 11, b'O'));
            for x in eyes {
                put(x, 12, b'E');
                put(x, 13, b'E');
            }
        }
        Face::Angry => {
            for (x, y) in [(11, 10), (12, 10), (13, 11), (24, 10), (23, 10), (22, 11)] {
                put(x, y, b'O');
            }
            for x in eyes {
                put(x, 12, b'E');
                put(x, 13, b'E');
            }
            (15..=20).for_each(|x| put(x, 16, b'M'));
        }
        Face::Exhausted => {
            for x in [11usize, 12, 13, 22, 23, 24] {
                put(x, 11, b'S');
                put(x, 12, b'O');
            }
            eyes.iter().for_each(|&x| put(x, 13, b'S'));
        }
        Face::LookLeft | Face::LookRight => {
            let shift: usize = if face == Face::LookLeft { 11 } else { 13 };
            for x in [shift, shift + 10] {
                for y in 11..=12 {
                    put(x, y, b'E');
                    put(x + 1, y, b'E');
                }
                put(x, 11, b'W');
            }
        }
        Face::Startled => {
            for x in [11usize, 22] {
                put(x + 1, 9, b'O');
                put(x + 2, 9, b'O');
                for y in 11..=13 {
                    for dx in 0..3 {
                        put(x + dx, y, b'E');
                    }
                }
                put(x, 11, b'W');
                put(x + 1, 11, b'W');
                put(x, 12, b'W');
            }
            (15..=20).for_each(|x| put(x, 16, b'M'));
        }
    }
}

/// Corpo no ar: o Idle sem sombra, 3 linhas acima, para os pés caberem embaixo.
fn airborne_body(face: Face, godfather: bool) -> Grid {
    let mut base = parse_rows(&IDLE_FRAME);
    base[30] = [b'.'; SPRITE_W];
    apply_face(&mut base, face, 0);
    if godfather {
        costume::dress_front(&mut base, Pose::Stand);
    }
    let mut out = [[b'.'; SPRITE_W]; SPRITE_H];
    out[..SPRITE_H - 3].copy_from_slice(&base[3..]);
    out
}

fn wings_up(g: &mut Grid, y: usize, godfather: bool) {
    let wing = WING_UP.map(|row| {
        if godfather {
            costume::sleeve(row)
        } else {
            row.to_string()
        }
    });
    stamp(g, &wing.each_ref().map(String::as_str), 0, y);
    for (dy, row) in wing.iter().enumerate() {
        for (dx, c) in row.bytes().enumerate() {
            if c != b'.' {
                g[y + dy][SPRITE_W - 1 - dx] = c;
            }
        }
    }
}

/// Perfil virado para a direita: passada aberta (`wide`) ou pés juntos.
fn walking(wide: bool, face: Face, godfather: bool) -> Grid {
    let mut g = parse_rows(&SIDE_ROWS);
    // Só o que se vê de lado: olho fechado e sobrancelha.
    match face {
        Face::Blink => {
            g[7..=9].iter_mut().for_each(|row| row[22..=23].fill(b'Y'));
            g[8][22] = b'O';
            g[8][23] = b'O';
        }
        Face::Angry | Face::Annoyed => {
            for (x, y) in [(20, 5), (21, 5), (22, 6), (23, 6), (24, 6)] {
                g[y][x] = b'O';
            }
        }
        _ => {}
    }
    if godfather {
        costume::dress_side(&mut g);
        costume::smoke(&mut g, usize::from(wide), 32, 7);
    }
    let (back, front) = if wide {
        ((9, 26), (19, 27))
    } else {
        ((12, 27), (16, 26))
    };
    stamp(&mut g, &FOOT_SIDE, back.0, back.1);
    stamp(&mut g, &FOOT_SIDE, front.0, front.1);
    g
}

const ZED: [&str; 4] = ["BBBB", "..B.", ".B..", "BBBB"];

#[cfg(test)]
pub fn compose(pose: Pose, face: Face) -> Grid {
    compose_dressed(pose, face, false)
}

/// O pato numa pose, com ou sem o figurino do Modo Padrinho.
pub fn compose_dressed(pose: Pose, face: Face, godfather: bool) -> Grid {
    // Os corpos de frente desenhados à mão, já vestidos.
    let front = |rows: &[&str; SPRITE_H], face_dy: Option<usize>| {
        let mut g = parse_rows(rows);
        if let Some(dy) = face_dy {
            apply_face(&mut g, face, dy);
        }
        if godfather {
            costume::dress_front(&mut g, pose);
        }
        g
    };
    match pose {
        Pose::Stand => {
            let mut g = front(&IDLE_FRAME, Some(0));
            if godfather {
                costume::smoke(&mut g, 0, 30, 10);
            }
            g
        }
        Pose::Breathe => {
            let base = front(&IDLE_FRAME, Some(0));
            let mut out = [[b'.'; SPRITE_W]; SPRITE_H];
            out[..21].copy_from_slice(&base[1..22]);
            out[21] = base[22];
            out[22..].copy_from_slice(&base[22..]);
            out[20] = base[21];
            if godfather {
                costume::smoke(&mut out, 1, 30, 9);
            }
            out
        }
        Pose::Press1 => front(&SQUEEZE1_FRAME, None),
        Pose::Press2 => front(&PRESS2_ROWS, None),
        Pose::Press3 => front(&SQUEEZE2_FRAME, None),
        Pose::Land => front(&LAND_FRAME, Some(1)),
        Pose::WalkA | Pose::WalkB => walking(pose == Pose::WalkA, face, godfather),
        Pose::WalkLeftA | Pose::WalkLeftB => {
            let mut g = walking(pose == Pose::WalkLeftA, face, godfather);
            g.iter_mut().for_each(|row| row.reverse());
            g
        }
        Pose::SleepA | Pose::SleepB => {
            let mut g = compose_dressed(Pose::Land, face, godfather);
            let (x, y) = if pose == Pose::SleepA {
                (27, 4)
            } else {
                (30, 1)
            };
            stamp(&mut g, &ZED, x, y);
            g
        }
        Pose::HangA | Pose::HangB => {
            let mut g = airborne_body(face, godfather);
            let (long_x, short_x) = if pose == Pose::HangA {
                (11, 19)
            } else {
                (19, 11)
            };
            stamp(&mut g, &FOOT_LONG, long_x, 27);
            stamp(&mut g, &FOOT_SHORT, short_x, 27);
            g
        }
        Pose::Grabbed => {
            let mut g = airborne_body(face, godfather);
            wings_up(&mut g, 13, godfather);
            stamp(&mut g, &FOOT_SHORT, 8, 27);
            stamp(&mut g, &FOOT_SHORT, 22, 27);
            g
        }
        Pose::Fall => {
            let mut g = airborne_body(face, godfather);
            wings_up(&mut g, 11, godfather);
            stamp(&mut g, &FOOT_LONG, 10, 27);
            stamp(&mut g, &FOOT_LONG, 20, 27);
            g
        }
    }
}

/// Linha lisa do corpo: tirar ou repetir uma não distorce o contorno.
const SQUASH_ROW: usize = 23;

/// Achata (`rows > 0`) ou estica (`rows < 0`) em linhas inteiras, sem reamostrar:
/// o que está acima desce ou sobe, e a base fica onde está.
pub fn squash(grid: &Grid, rows: i32) -> Grid {
    let mut g = *grid;
    let blank = [b'.'; SPRITE_W];
    for _ in 0..rows.max(0) {
        g.copy_within(0..SQUASH_ROW, 1);
        g[0] = blank;
    }
    for _ in 0..(-rows).max(0) {
        // Só estica enquanto sobra céu, para não cortar a cabeça.
        if g[0] != blank {
            break;
        }
        g.copy_within(1..=SQUASH_ROW, 0);
    }
    g
}

fn parse_rows(rows: &[&str; SPRITE_H]) -> [[u8; SPRITE_W]; SPRITE_H] {
    let mut g = [[b'.'; SPRITE_W]; SPRITE_H];
    for (y, row) in rows.iter().enumerate() {
        g[y].copy_from_slice(row.as_bytes());
    }
    g
}

/// Destination surface descriptor for nearest-neighbor sprite blitting.
pub struct Surface<'a> {
    pub pixels: &'a mut [u32],
    pub width: usize,
    pub height: usize,
    pub origin_x: usize,
    pub origin_y: usize,
    pub pixel_scale: usize,
}

/// Desenha uma pose em blocos inteiros. `lean` desloca cada linha em pixels
/// lógicos inteiros, mais embaixo do que em cima, sem reamostrar.
pub fn draw_grid_bgra(grid: &Grid, dst: &mut Surface<'_>, lean: f32) {
    let s = dst.pixel_scale.max(1) as i32;
    for (sy, row) in grid.iter().enumerate() {
        let shift = (lean * sy as f32 / (SPRITE_H - 1) as f32).round() as i32;
        for (sx, &ch) in row.iter().enumerate() {
            let px = premultiplied(ch);
            if px == 0 {
                continue;
            }
            let x0 = dst.origin_x as i32 + (sx as i32 + shift) * s;
            let y0 = dst.origin_y as i32 + sy as i32 * s;
            for y in y0.max(0)..(y0 + s).min(dst.height as i32) {
                for x in x0.max(0)..(x0 + s).min(dst.width as i32) {
                    dst.pixels[y as usize * dst.width + x as usize] = px;
                }
            }
        }
    }
}

fn premultiplied(ch: u8) -> u32 {
    let [r, g, b, a] = palette_color(ch);
    let mul = |c: u8| (c as u32 * a as u32 + 127) / 255;
    ((a as u32) << 24) | (mul(r) << 16) | (mul(g) << 8) | mul(b)
}

/// O pato parado num ícone quadrado (`size x size`, BGRA premultiplicado).
pub fn draw_icon_bgra(size: usize) -> Vec<u32> {
    let grid = compose_dressed(Pose::Stand, Face::Normal, false);
    (0..size * size)
        .map(|i| {
            let x = (i % size) * SPRITE_W / size;
            let y = (i / size) * SPRITE_H / size;
            premultiplied(grid[y][x])
        })
        .collect()
}

#[cfg(test)]
pub(crate) fn write_bmp_24(path: &std::path::Path, w: usize, h: usize, rgba: &[u8]) {
    let row_stride = (w * 3 + 3) & !3;
    let img_size = row_stride * h;
    let file_size = 54 + img_size;
    let mut out = vec![0u8; file_size];
    out[0..2].copy_from_slice(b"BM");
    out[2..6].copy_from_slice(&(file_size as u32).to_le_bytes());
    out[10..14].copy_from_slice(&54u32.to_le_bytes());
    out[14..18].copy_from_slice(&40u32.to_le_bytes());
    out[18..22].copy_from_slice(&(w as i32).to_le_bytes());
    out[22..26].copy_from_slice(&(-(h as i32)).to_le_bytes()); // top-down
    out[26..28].copy_from_slice(&1u16.to_le_bytes());
    out[28..30].copy_from_slice(&24u16.to_le_bytes());
    out[34..38].copy_from_slice(&(img_size as u32).to_le_bytes());
    for y in 0..h {
        for x in 0..w {
            let s = (y * w + x) * 4;
            let d = 54 + y * row_stride + x * 3;
            out[d] = rgba[s + 2];
            out[d + 1] = rgba[s + 1];
            out[d + 2] = rgba[s];
        }
    }
    std::fs::write(path, out).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    const AIR: [Pose; 4] = [Pose::Grabbed, Pose::HangA, Pose::HangB, Pose::Fall];

    fn top_row(g: &Grid) -> usize {
        g.iter().position(|r| r.iter().any(|&c| c != b'.')).unwrap()
    }

    #[test]
    fn airborne_poses_have_feet_and_no_shadow() {
        for pose in AIR {
            let g = compose(pose, Face::Normal);
            assert!(
                g[27..].iter().any(|r| r.contains(&b'B')),
                "{pose:?} sem pés"
            );
            assert!(!g.iter().any(|r| r.contains(&b'G')), "{pose:?} com sombra");
        }
    }

    #[test]
    fn squash_moves_the_crown_by_whole_rows_and_keeps_the_base() {
        let top = |g: &Grid| g.iter().position(|r| r.contains(&b'O')).unwrap();
        let stand = compose(Pose::Stand, Face::Normal);
        for rows in -2..=2 {
            let g = squash(&stand, rows);
            assert_eq!(top(&g) as i32, top(&stand) as i32 + rows);
            assert_eq!(g[29], stand[29]);
        }
    }

    #[test]
    fn walking_shows_a_profile_that_faces_the_way_it_goes() {
        // Coluna média do bico.
        let bill = |p: Pose| {
            let g = compose(p, Face::Normal);
            let xs: Vec<usize> = (0..20)
                .flat_map(|y| (0..SPRITE_W).filter(move |&x| g[y][x] == b'B'))
                .collect();
            xs.iter().sum::<usize>() / xs.len()
        };
        assert!(bill(Pose::WalkA) > 26);
        assert!(bill(Pose::WalkLeftA) < 10);
        for (right, left) in [
            (Pose::WalkA, Pose::WalkLeftA),
            (Pose::WalkB, Pose::WalkLeftB),
        ] {
            let mut mirrored = compose(right, Face::Angry);
            mirrored.iter_mut().for_each(|row| row.reverse());
            assert!(mirrored == compose(left, Face::Angry));
        }
        assert!(compose(Pose::WalkA, Face::Normal) != compose(Pose::WalkB, Face::Normal));
    }

    #[test]
    fn walk_and_sleep_frames_alternate() {
        for (a, b) in [(Pose::WalkA, Pose::WalkB), (Pose::SleepA, Pose::SleepB)] {
            assert_ne!(compose(a, Face::Normal), compose(b, Face::Normal));
        }
        let left = compose(Pose::Stand, Face::LookLeft);
        assert_ne!(left, compose(Pose::Stand, Face::LookRight));
    }

    #[test]
    fn hang_frames_differ_only_in_feet() {
        let a = compose(Pose::HangA, Face::Normal);
        let b = compose(Pose::HangB, Face::Normal);
        assert_eq!(a[..27], b[..27]);
        assert_ne!(a[27..], b[27..]);
    }

    #[test]
    fn press_stages_get_progressively_flatter() {
        let [a, b, c] =
            [Pose::Press1, Pose::Press2, Pose::Press3].map(|p| top_row(&compose(p, Face::Normal)));
        assert!(a < b && b < c, "{a} {b} {c}");
    }

    #[test]
    fn grounded_poses_rest_on_row_29() {
        use Pose::*;
        for pose in [Stand, Breathe, Press1, Press2, Press3, Land] {
            let g = compose(pose, Face::Normal);
            assert!(g[29].contains(&b'O'), "{pose:?}");
            assert!(g[30].iter().all(|&c| c == b'.' || c == b'G'), "{pose:?}");
        }
    }

    #[test]
    fn write_pose_sheet() {
        let looks = [
            (Pose::Stand, Face::Normal),
            (Pose::Press1, Face::Normal),
            (Pose::Press2, Face::Normal),
            (Pose::Press3, Face::Normal),
            (Pose::Land, Face::Normal),
            (Pose::Grabbed, Face::Startled),
            (Pose::HangA, Face::Normal),
            (Pose::HangB, Face::Normal),
            (Pose::Fall, Face::Startled),
            (Pose::HangA, Face::Angry),
            (Pose::WalkA, Face::LookRight),
            (Pose::WalkB, Face::LookLeft),
            (Pose::Stand, Face::LookLeft),
            (Pose::SleepA, Face::Blink),
            (Pose::SleepB, Face::Blink),
        ];
        let (scale, pad, cols) = (6usize, 16usize, 5usize);
        let (tw, th) = (SPRITE_W * scale, SPRITE_H * scale);
        let rows = looks.len().div_ceil(cols);
        let (w, h) = (cols * tw + (cols + 1) * pad, rows * th + (rows + 1) * pad);
        let mut rgba = vec![60u8; w * h * 4];
        for (i, (pose, face)) in looks.into_iter().enumerate() {
            let (ox, oy) = (pad + (i % cols) * (tw + pad), pad + (i / cols) * (th + pad));
            let grid = compose(pose, face);
            for ty in 0..th {
                for tx in 0..tw {
                    let [r, g, b, a] = palette_color(grid[ty / scale][tx / scale]);
                    let af = a as f32 / 255.0;
                    let di = ((oy + ty) * w + ox + tx) * 4;
                    for (k, c) in [r, g, b].into_iter().enumerate() {
                        rgba[di + k] = (c as f32 * af + 232.0 * (1.0 - af)) as u8;
                    }
                }
            }
        }
        std::fs::create_dir_all("target").unwrap();
        write_bmp_24(std::path::Path::new("target/duck_poses.bmp"), w, h, &rgba);
    }

    #[test]
    fn all_handcrafted_frames_have_exact_dimensions() {
        for (name, rows) in [
            ("IDLE_FRAME", &IDLE_FRAME),
            ("SQUEEZE1_FRAME", &SQUEEZE1_FRAME),
            ("SQUEEZE2_FRAME", &SQUEEZE2_FRAME),
            ("LAND_FRAME", &LAND_FRAME),
        ] {
            for (y, row) in rows.iter().enumerate() {
                assert_eq!(row.len(), SPRITE_W, "{name} row {y} length mismatch");
            }
        }
    }

    #[test]
    fn grounded_poses_have_mirrored_silhouettes() {
        use Pose::*;
        for pose in [Stand, Press1, Press2, Press3, Land] {
            for (y, row) in compose(pose, Face::Normal).iter().enumerate() {
                for x in 0..(SPRITE_W / 2) {
                    let l = palette_color(row[x])[3] > 0;
                    let r = palette_color(row[SPRITE_W - 1 - x])[3] > 0;
                    assert_eq!(l, r, "{pose:?} asymmetry at row {y}, col {x}");
                }
            }
        }
    }
}
