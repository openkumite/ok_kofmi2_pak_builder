//! What a move's effects do: the disc says where and when they start and gives each its own numbers (a distance, a speed, a
//! turn, which blows it gives); what those numbers mean was told from their values and from how the moves look.
use crate::moves::{Blow, Effect, Fighter};
use glam::Vec2;

/// Whose (a fighter's number), which, and what its numbers are, after the place (`!`: there is no place): `r` how far it
/// goes (cm), `v` its speed (cm a tick), `d` what that changes by, `x` how much
/// farther ahead it is (cm), `a` and `A` how steeply it rises or falls (degrees),
/// `t` for how long the next blow is out, `b` a blow, `_` not known.
const MEANINGS: [(u8, u8, &str); 136] = [
    (0, 0, "__b"),
    (0, 1, "b"),
    (0, 2, "__b"),
    (0, 3, "b"),
    (0, 9, "tbtb"),
    (0, 10, "rvb"),
    (0, 12, "b"),
    (0, 14, "_b"),
    (1, 0, "__b"),
    (1, 1, "b"),
    (1, 2, "__b"),
    (1, 6, "__b"),
    (1, 7, "rvbbb"),
    (1, 9, "_b"),
    (2, 0, "b"),
    (2, 1, "rvb__a"),
    (2, 2, "__b"),
    (2, 4, "rvb"),
    (2, 7, "__b"),
    (3, 0, "rvb"),
    (3, 1, "b"),
    (3, 5, "b"),
    (3, 8, "b"),
    (3, 10, "tbtbtb"),
    (4, 0, "rvb"),
    (4, 1, "rvb"),
    (4, 4, "rvb"),
    (5, 1, "_b"),
    (8, 0, "vdb"),
    (8, 1, "b"),
    (8, 2, "rvb"),
    (8, 3, "__b"),
    (8, 5, "__b"),
    (8, 6, "b"),
    (8, 8, "_bbbbb"),
    (9, 0, "rvb"),
    (9, 1, "__b"),
    (9, 2, "_b"),
    (9, 4, "__b"),
    (9, 5, "__Av_b"),
    (9, 6, "b"),
    (9, 7, "____vbb"),
    (9, 14, "rvb"),
    (9, 16, "_b_"),
    (10, 0, "rvb"),
    (10, 1, "rvb__b"),
    (10, 2, "__Avb"),
    (10, 3, "_b"),
    (10, 4, "_b"),
    (11, 0, "__b"),
    (11, 1, "rvb"),
    (11, 2, "b"),
    (11, 4, "b"),
    (13, 0, "rvb"),
    (13, 3, "b"),
    (13, 4, "_b"),
    (13, 8, "_rvb"),
    (13, 14, "__vbb"),
    (13, 15, "_b"),
    (14, 0, "__av_b"),
    (14, 1, "r_vbb_"),
    (14, 2, "b"),
    (14, 5, "b"),
    (14, 6, "bb"),
    (14, 7, "b"),
    (14, 8, "____bb"),
    (15, 0, "rvb"),
    (15, 2, "rvb"),
    (15, 3, "_b"),
    (15, 4, "_b"),
    (15, 5, "rv_b__b__b"),
    (15, 6, "rv_b__A"),
    (16, 2, "_b"),
    (17, 0, "b"),
    (17, 1, "____b"),
    (17, 3, "b"),
    (17, 4, "rvb"),
    (17, 5, "b"),
    (18, 0, "rvb"),
    (18, 1, "_b"),
    (18, 3, "x_b"),
    (18, 4, "rv_b"),
    (18, 5, "tbtbtb"),
    (18, 13, "rvbbb"),
    (19, 0, "b"),
    (19, 2, "b"),
    (19, 3, "b"),
    (19, 5, "_b"),
    (20, 2, "b_"),
    (20, 3, "b"),
    (20, 4, "b"),
    (20, 5, "bvr"),
    (20, 6, "b_"),
    (20, 8, "b"),
    (20, 9, "b"),
    (20, 10, "brv"),
    (20, 12, "b"),
    (20, 13, "bb"),
    (20, 15, "b"),
    (21, 0, "!_____bb"),
    (21, 1, "!_____bb"),
    (22, 0, "vrb"),
    (22, 2, "rvb__a"),
    (22, 4, "b"),
    (22, 6, "rvb__a"),
    (22, 7, "b"),
    (23, 3, "__bbb"),
    (23, 4, "_b"),
    (23, 5, "r__avb"),
    (23, 9, "__bbb"),
    (24, 0, "rvb"),
    (24, 1, "!tbtb"),
    (24, 2, "!tbtbtb"),
    (26, 0, "vrb"),
    (26, 2, "rvb__a"),
    (26, 5, "bb_"),
    (26, 6, "rvb__a"),
    (26, 7, "ba"),
    (27, 0, "!_____bb"),
    (29, 0, "rvb"),
    (29, 3, "rvab"),
    (29, 4, "_b"),
    (29, 6, "_rvb"),
    (30, 0, "rvb"),
    (30, 1, "_b"),
    (30, 2, "rvb_b"),
    (30, 3, "x_b"),
    (30, 4, "rv_bbb"),
    (30, 7, "_bb"),
    (30, 11, "b__b_b"),
    (31, 0, "!__bb"),
    (31, 1, "!__bb"),
    (31, 2, "!__b"),
    (31, 3, "!__b"),
    (37, 0, "!avb"),
    (37, 1, "!__b_"),
];
/// Blows that go off one after another without a time of their own are so many ticks apart.
const APART: u16 = 8;
/// How long what stays where it is lasts, in ticks.
const STAYS: u16 = 18;
/// Fio's guns: their numbers do not say how fast.
const BULLET: f32 = 0.45;

/// An effect that is out.
#[derive(Clone, Debug)]
pub struct Shot {
    pub owner: usize,
    /// Which one: a fighter's number, or none for a common one, and its own.
    pub kind: (Option<u8>, u8),
    pub pos: Vec2,
    pub height: f32,
    pub way: Vec2,
    /// Metres a tick, along its way and up, and what the first changes by.
    pub speed: f32,
    pub climb: f32,
    slow: f32,
    pub age: u16,
    pub life: u16,
    pub big: bool,
    /// How far around it its blows are felt.
    reach: f32,
    /// On the owner, whose motion it belongs to.
    pub on: Option<(u16, Vec2)>,
    /// Which of the owner's blows are out from when on, those still to come.
    pub blows: Vec<(u16, usize)>,
    /// How many of them each player has had, and when the last.
    met: [(u8, u16); 4],
    /// The motion it came from.
    pub motion: u16,
}

impl Shot {
    pub fn new(
        f: &Fighter,
        e: &Effect,
        motion: u16,
        class: u8,
        (owner, pos, height, face): (usize, Vec2, f32, Vec2),
    ) -> Self {
        let &Effect(_, whose, which, ref numbers) = e;
        let who = whose.checked_sub(1);
        let meaning = MEANINGS.iter().find(|m| Some(m.0) == who && m.1 == which).map_or("", |m| m.2);
        let (placed, rest) =
            if meaning.starts_with('!') { (false, &numbers[..]) } else { (true, numbers.get(3..).unwrap_or_default()) };
        let place = |k: usize| numbers.get(k).copied().unwrap_or(0.);
        // out of the hands, for those without a place
        let [ahead, up, side] = if placed { [place(0), place(1), place(2)] } else { [70., 115., 0.] }.map(|x| x * 0.01);
        let mut shot = Self {
            owner,
            kind: (who, which),
            pos: pos + face * ahead + face.perp() * side,
            height: height + up,
            way: face,
            speed: 0.,
            climb: 0.,
            slow: 0.,
            age: 0,
            life: STAYS,
            big: class >= 20,
            reach: 0.,
            on: None,
            blows: vec![],
            met: [(0, 0); 4],
            motion,
        };
        let (mut range, mut turn, mut at, mut timed) = (0., 0f32, 0, false);
        // a move's own limbs may give the same blow
        let own = |b: usize| f.motion(motion).hits.iter().any(|h| h.3 == b);
        for (c, &x) in meaning.trim_start_matches('!').chars().zip(rest) {
            match c {
                'r' => range = x * 0.01,
                'v' => shot.speed = x * 0.01,
                'x' => shot.pos += face * x * 0.01,
                'd' => shot.slow = x * 0.01,
                'a' => turn = x,
                'A' => turn = -x,
                't' => {
                    timed = true;
                    if shot.blows.is_empty() {
                        at = 0;
                    }
                    shot.life = at + x as u16;
                }
                'b' if x > 0. => {
                    let blow = x as usize;
                    if f.blows.get(blow).is_some_and(|b| b.reaction < 255) && !own(blow) {
                        shot.blows.push((at, blow));
                    }
                    at = if timed { shot.life } else { at + APART };
                }
                _ => {}
            }
        }
        // B. Jenet's wave says nothing of itself
        if shot.kind == (Some(32), 1) {
            (shot.speed, range) = (0.1, 8.);
            shot.blows = vec![(0, if motion == 309 { 78 } else { 79 })];
        }
        if who == Some(31) && !shot.blows.is_empty() {
            (shot.speed, range) = (BULLET, 9.);
        }
        if shot.speed > 0. {
            let (sin, cos) = turn.to_radians().sin_cos();
            shot.life = match () {
                _ if shot.slow < 0. => (shot.speed / -shot.slow) as u16,
                _ if range > 0. => (range / shot.speed) as u16,
                _ => 90,
            }
            .clamp(4, 150);
            (shot.speed, shot.climb) = (shot.speed * cos, shot.speed * sin);
        } else if !timed {
            shot.life = shot.life.max(at + APART).max(if shot.big { 30 } else { 0 });
        }
        // from under the floor it comes out of it; what flies high above everybody comes down on who stands 3 m ahead
        shot.height = shot.height.max(0.);
        if shot.speed > 0. && turn == 0. && height + up > 2.2 {
            shot.climb = -shot.speed * (height + up - 1.) / 3.;
        }
        // what stays is as large as its picture; a super move's around the fighter fills the arena's middle
        shot.reach = match () {
            _ if shot.speed > 0. => 0.4,
            _ if shot.big && ahead <= 0. => 2.5,
            _ if ahead.abs() < 0.05 || shot.blows.len() > 2 => 1.2,
            _ => 0.65,
        } + if shot.big && ahead > 0. { 0.35 } else { 0. };
        // what only shows goes with who it is on
        if shot.blows.is_empty() && shot.speed == 0. && up > 0.2 {
            shot.on = Some((motion, shot.pos - pos));
        }
        shot
    }
    pub fn flies(&self) -> bool {
        self.speed > 0. && !self.blows.is_empty()
    }
    pub fn size(&self) -> f32 {
        self.reach
    }
    /// It stands on the floor, or runs along it.
    pub fn low(&self) -> bool {
        self.height < 0.15 && self.climb == 0.
    }
    /// A tick later; whether it is still there.
    pub fn step(&mut self) -> bool {
        self.age += 1;
        self.pos += self.way * self.speed;
        self.speed = (self.speed + self.slow).max(0.);
        self.height += self.climb;
        self.age < self.life && self.height > -0.1
    }
    /// The blow that is out now for player j.
    pub fn blow(&self, j: usize) -> Option<usize> {
        let (had, when) = self.met[j];
        let &(from, blow) = self.blows.get(usize::from(had))?;
        (self.age >= from && (had == 0 || self.age >= when + APART)).then_some(blow)
    }
    /// Player j has had it. Whether it is spent.
    pub fn meet(&mut self, j: usize) -> bool {
        self.met[j] = (self.met[j].0 + 1, self.age);
        self.speed > 0. && usize::from(self.met[j].0) >= self.blows.len()
    }
    /// Whether it reaches a body there.
    pub fn reaches(&self, pos: Vec2, height: f32) -> bool {
        // from the floor up, what stands on it is as tall as a man
        let (low, high) = if self.low() { (0., 1.8) } else { (self.height - self.size(), self.height + self.size()) };
        self.pos.distance(pos) < self.size() + 0.15 && height < high && height + 1.7 > low
    }
}

/// The blows it gives.
pub fn gives(f: &Fighter, e: &Effect, motion: u16) -> Vec<usize> {
    Shot::new(f, e, motion, 0, (0, Vec2::ZERO, 0., Vec2::X)).blows.iter().map(|b| b.1).collect()
}
/// Whether an effect of this kind gives blows, and whether they fly.
pub fn harms(f: &Fighter, e: &Effect, motion: u16) -> (bool, bool) {
    let s = Shot::new(f, e, motion, 0, (0, Vec2::ZERO, 0., Vec2::X));
    let harm = s.blows.iter().any(|b| f.blows.get(b.1).is_some_and(Blow::hurts));
    (harm, harm && s.speed > 0.)
}
