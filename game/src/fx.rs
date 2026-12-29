//! How effects look: each is a few of the disc's own pictures that turn to the eye. Which picture an effect uses, and how large
//! it is, was told from the pictures' files, one for each fighter, and from recordings.
use crate::{fight::Fight, shots::Shot};
use glam::Vec3;
use std::collections::HashMap;

/// The parts of the pictures, as shares of their width and height.
pub type Cells = HashMap<String, Vec<[f32; 4]>>;

#[derive(Clone, Copy)]
enum Part {
    /// Cells one after another, again and again or once through the effect's life.
    Loop(usize, usize),
    Once(usize, usize),
    /// Left, top, width, height.
    Whole([f32; 4]),
}
use Part::*;

#[derive(Clone, Copy)]
struct Look {
    picture: &'static str,
    part: Part,
    /// Width and height in metres.
    size: [f32; 2],
    tint: [f32; 3],
    /// Its light is added to what is behind it.
    glows: bool,
    /// Turns a tick, in radians.
    spin: f32,
}
const fn look(picture: &'static str, part: Part, size: [f32; 2]) -> Look {
    Look { picture, part, size, tint: [1.; 3], glows: true, spin: 0. }
}
impl Look {
    const fn tint(self, tint: [f32; 3]) -> Self {
        Self { tint, ..self }
    }
    const fn spin(self, spin: f32) -> Self {
        Self { spin, ..self }
    }
    const fn solid(self) -> Self {
        Self { glows: false, ..self }
    }
}

const PURPLE: [f32; 3] = [0.75, 0.3, 1.];
const BLUE: [f32; 3] = [0.45, 0.7, 1.];
const STAR: Look = look("common_02", Whole([0.5, 0.5, 0.5, 0.5]), [2.2, 2.2]);
const RING: Look = look("common_01", Once(0, 7), [2.6, 2.6]);
const DUST: Look = look("common_01", Once(8, 37), [0.9, 0.9]).solid();
const SPARK: Look = look("common_00", Once(0, 23), [0.5, 0.5]);
const FIRE: Look = look("common_00", Once(26, 41), [0.8, 0.8]);

/// Of a fighter: what flies, what bursts where it is, and what stands on the floor or runs along it.
fn looks(who: u8) -> [Look; 3] {
    let orb = |picture, a, b| look(picture, Loop(a, b), [0.75, 0.75]);
    let burst = |picture, a, b| look(picture, Once(a, b), [1.1, 1.1]);
    let wall = |picture, part| look(picture, part, [0.9, 1.8]);
    match who {
        0 => {
            [look("ky_00", Loop(0, 15), [0.8, 1.2]), burst("ky_00", 16, 27), wall("ky_00", Whole([0.5, 0.5, 0.5, 0.5]))]
        }
        1 => {
            let ball = look("ma_00", Whole([0., 0., 0.47, 1.]), [0.9, 0.9]).spin(0.3);
            [ball, ball, ball]
        }
        2 => [look("kd_00", Loop(16, 31), [0.9, 0.9]), burst("kd_00", 0, 14), look("kd_00", Loop(16, 31), [0.8, 0.8])],
        3 => [wall("te_pg", Loop(3, 9)), burst("common_00", 26, 41), wall("te_pg", Once(0, 15))],
        4 => {
            let disc = look("ry_hs", Whole([0.03, 0.02, 0.44, 0.45]), [0.8, 0.8]).spin(0.35);
            [disc, disc, disc]
        }
        5 => [orb("ra_00", 0, 6), burst("ra_00", 0, 13), burst("ra_00", 0, 13)],
        8 => [orb("sh_00", 13, 27), burst("sh_00", 0, 12), wall("sh_00", Loop(13, 27))],
        9 => [orb("at_00", 0, 3), burst("at_00", 8, 17), burst("at_00", 8, 17)],
        10 => {
            let [a, b] = [orb("yu_00", 0, 9), look("yu_00", Whole([0., 0., 0.5, 0.5]), [1., 1.]).spin(0.3)];
            [a.tint(BLUE), b.tint(BLUE), a.tint(BLUE)]
        }
        11 => [
            look("io_00", Loop(13, 28), [0.8, 1.1]).tint(PURPLE),
            burst("io_00", 0, 12).tint(PURPLE),
            look("io_00", Loop(13, 28), [0.9, 1.4]).tint(PURPLE),
        ],
        13 | 29 => [
            look("ro_00", Whole([0.17, 0.75, 0.2, 0.22]), [0.8, 0.8]),
            look("ro_00", Whole([0.02, 0.02, 0.38, 0.42]), [1.2, 1.2]).tint(BLUE).spin(0.2),
            look("ng_00", Whole([0.42, 0., 0.17, 1.]), [0.7, 1.9]).tint(BLUE),
        ],
        14 => [orb("le_00", 0, 13), look("le_00", Loop(0, 13), [1., 1.]), look("le_00", Loop(0, 13), [1., 1.])],
        15 | 16 => [orb("al_00", 2, 5), burst("al_00", 0, 7), burst("al_00", 0, 7)],
        17 => {
            let flame = look("li_00", Whole([0.04, 0.02, 0.42, 0.96]), [0.8, 1.9]);
            [flame, flame, flame]
        }
        18 => [orb("mi_00", 0, 9), look("mi_00", Loop(10, 17), [0.9, 0.9]), look("mi_00", Loop(10, 17), [1.1, 1.1])],
        19 => {
            let flame = look("du_00", Whole([0.25, 0.02, 0.5, 0.48]), [1.6, 1.8]);
            [flame, look("du_01", Whole([0., 0., 1., 1.]), [1.4, 1.4]).spin(0.1), flame]
        }
        20 => {
            let ice = look("kl_00a", Whole([0., 0.5, 1., 0.25]), [1.1, 0.7]);
            [ice, ice, look("kl_00a", Whole([0., 0.5, 1., 0.25]), [1.6, 1.2])]
        }
        22 => [wall("na_00", Loop(4, 7)), burst("common_00", 26, 41), wall("na_00", Once(0, 10))],
        23 => {
            let ball = look("lu_00", Whole([0.62, 0.5, 0.38, 0.37]), [1., 1.]).spin(0.1);
            [ball, ball, ball]
        }
        24 => {
            let swirl = look("ji_00", Whole([0.64, 0.17, 0.33, 0.32]), [1.1, 1.1]).spin(0.3);
            [orb("ji_00", 0, 9).solid(), swirl, swirl]
        }
        26 => [wall("hh_00", Loop(4, 7)), burst("common_00", 26, 41), wall("hh_00", Once(0, 10))],
        30 => [orb("ni_00", 0, 7), look("ni_00", Loop(8, 17), [0.9, 0.9]), look("ni_00", Loop(0, 7), [1.2, 1.2])],
        31 => {
            let shot = look("fi_00", Whole([0.53, 0., 0.47, 0.25]), [0.7, 0.35]);
            [shot, shot, shot]
        }
        32 => [
            look("common_03", Loop(3, 8), [1., 1.5]).tint(BLUE),
            look("common_03", Once(0, 12), [0.9, 1.4]).tint(BLUE),
            look("common_03", Once(0, 12), [1.1, 1.7]).tint(BLUE),
        ],
        _ => [SPARK, SPARK, DUST],
    }
}
/// Those everybody has: the flash of a super move, dust where somebody falls or steps, and small lights. The others are not
/// told apart, and none is drawn for them.
fn common(which: u8) -> Option<Look> {
    Some(match which {
        48 | 50 | 52 | 54 | 72 | 74 => STAR,
        49 | 51 | 53 | 55 | 73 | 75 => RING,
        43 | 44 => DUST,
        60 => Look { size: [0.5, 0.5], ..DUST },
        6 | 8 | 9 | 11 | 12 | 14 | 30 | 33 | 64 => SPARK,
        _ => return None,
    })
}

/// A part of a picture that stands in the world and turns to the eye.
#[derive(Clone, Copy, Debug)]
pub struct Quad {
    pub picture: &'static str,
    pub at: Vec3,
    half: [f32; 2],
    roll: f32,
    cell: [f32; 4],
    pub color: [f32; 4],
    pub glows: bool,
    /// It lies on the floor instead of turning to the eye.
    flat: bool,
}
impl Quad {
    fn new(l: Look, cells: &Cells, at: Vec3, (age, life): (u16, u16), size: f32) -> Option<Self> {
        let share = f32::from(age) / f32::from(life.max(1));
        let cell = match l.part {
            Whole(r) => r,
            Loop(a, b) => *cells.get(l.picture)?.get(a + usize::from(age) / 2 % (b + 1 - a))?,
            Once(a, b) => *cells.get(l.picture)?.get(a + ((share * (b + 1 - a) as f32) as usize).min(b - a))?,
        };
        // what has no last picture of its own fades at the end
        let left = if let Once(..) = l.part { 1. } else { ((1. - share) * 5.).min(1.) };
        let [r, g, b] = l.tint.map(|c| if l.glows { c * left } else { c });
        Some(Self {
            picture: l.picture,
            at,
            half: l.size.map(|s| s * size * 0.5),
            roll: l.spin * f32::from(age),
            cell,
            color: [r, g, b, left],
            glows: l.glows,
            flat: false,
        })
    }
    /// Stood on the floor.
    fn standing(mut self) -> Self {
        self.at.y += self.half[1] * 0.95;
        self
    }
    /// The places and the picture's coordinates of its two triangles.
    pub fn corners(&self, eye: Vec3, target: Vec3) -> [(Vec3, [f32; 2]); 6] {
        let ahead = (target - eye).normalize_or(Vec3::Z);
        let side = ahead.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = side.cross(ahead);
        let (side, up) = if self.flat { (Vec3::X, Vec3::NEG_Z) } else { (side, up) };
        let (sin, cos) = self.roll.sin_cos();
        let [l, t, w, h] = self.cell;
        [(0., 0.), (1., 0.), (1., 1.), (0., 0.), (1., 1.), (0., 1.)].map(|(u, v): (f32, f32)| {
            let (x, y) = ((2. * u - 1.) * self.half[0], (1. - 2. * v) * self.half[1]);
            (self.at + side * (x * cos - y * sin) + up * (x * sin + y * cos), [l + u * w, t + v * h])
        })
    }
}

fn shot(s: &Shot, cells: &Cells) -> Option<Quad> {
    let at = Vec3::new(s.pos.x, s.height, s.pos.y);
    let age = (s.age, s.life);
    let Some(who) = s.kind.0 else {
        let q = Quad::new(common(s.kind.1)?, cells, at, age, 1.)?;
        return Some(match () {
            _ if s.height > 0.1 => q,
            // the ring of a super move goes over the floor, a hair above it
            _ if q.glows => Quad { at: at + Vec3::Y * 0.02, flat: true, ..q },
            _ => q.standing(),
        });
    };
    let [fly, burst, low] = looks(who);
    let size = if s.blows.is_empty() { 0.6 } else { (s.size() / 0.4).min(2.) };
    match () {
        _ if s.low() => Quad::new(low, cells, at, age, size.min(1.4)).map(Quad::standing),
        _ if s.speed > 0. => Quad::new(fly, cells, at, age, size),
        _ => Quad::new(burst, cells, at, age, size),
    }
}

/// Everything that is to be seen of the effects now.
pub fn quads(f: &Fight, cells: &Cells) -> Vec<Quad> {
    let mut out: Vec<_> = f.shots.iter().filter_map(|s| shot(s, cells)).collect();
    if let Some(h) = f.impact {
        let look = match h.of {
            _ if h.blocked => Look { size: [0.8, 0.8], ..RING },
            1 => FIRE,
            6 | 7 => looks(11)[1],
            _ => SPARK,
        };
        let at = Vec3::new(h.point.x, h.height, h.point.y);
        out.extend(Quad::new(look, cells, at, (u16::from(h.age), 15), 1.));
    }
    out
}

/// All pictures that any effect uses.
pub fn pictures() -> Vec<&'static str> {
    let all = (0..38).flat_map(looks).chain([STAR, RING, DUST, SPARK, FIRE]);
    let mut names: Vec<_> = all.map(|l| l.picture).collect();
    names.sort_unstable();
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_faces_the_eye_and_stands_on_the_floor() {
        let q =
            Quad::new(looks(3)[2], &[("te_pg".into(), vec![[0., 0., 0.5, 0.5]; 16])].into(), Vec3::ZERO, (3, 18), 1.);
        let c = q.unwrap().standing().corners(Vec3::new(0., 1., 4.), Vec3::Y);
        assert!(c[2].0.y < 0.1 && c[0].0.y > 1.6, "{c:?}");
        // the picture's left is on the left of who looks along -Z
        assert!(c[0].0.x < 0. && c[0].1 == [0., 0.] && c[2].1 == [0.5, 0.5]);
    }
}
