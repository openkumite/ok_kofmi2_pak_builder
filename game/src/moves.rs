//! The disc's own commands and hits (the converter's moves.rs), and the choice of a move from what a player pressed.
use crate::shots::{gives, harms};
use serde::Deserialize;
use std::collections::{BTreeSet, HashMap};

#[derive(Deserialize)]
pub struct Fighter {
    pub name: String,
    pub costumes: Vec<Costume>,
    #[serde(default)]
    pub body: Body,
    pub commands: Vec<Command>,
    pub blows: Vec<Blow>,
    pub motions: HashMap<u16, Motion>,
}
/// In cm and ticks.
#[derive(Deserialize)]
pub struct Body {
    pub life: u16,
    /// Running is twice this, walking half.
    pub speed: f32,
    /// Forward and up at the start, and what pulls down: a jump, a short one, a short one from a run, one from a run.
    pub jumps: [[f32; 3]; 4],
}
impl Default for Body {
    fn default() -> Self {
        Self { life: 200, speed: 5., jumps: [[5.5, 18., 0.35], [5., 15., 0.35], [9., 15., 0.35], [10., 18., 0.35]] }
    }
}
#[derive(Deserialize)]
pub struct Costume {
    pub file: String,
    pub clips: Vec<Clip>,
    /// The nodes of its bones by their numbers, and of those of a skeleton of the other size, on which thrown ones move.
    #[serde(default)]
    pub bones: Vec<Option<usize>>,
    #[serde(default)]
    pub other: Vec<Option<usize>>,
    /// What throws choose the opponent's motion by: 0 a man, 1 a woman, 2 a large one.
    #[serde(default)]
    pub frame: u8,
    /// Of a motion that ends on the floor: whether on the back, and whether the head is ahead of the hips.
    #[serde(default)]
    pub lies: HashMap<u16, [bool; 2]>,
    #[serde(default)]
    pub cloth: Vec<crate::cloth::Item>,
    #[serde(default)]
    pub balls: Vec<crate::cloth::Ball>,
}
#[derive(Deserialize)]
#[serde(untagged)]
pub enum Clip {
    Own(String, f32),
    /// For a skeleton of the other size.
    #[allow(dead_code)]
    Other(String, f32, bool),
}
impl Clip {
    pub fn about(&self) -> (&str, f32) {
        match self {
            Self::Own(name, frames) | Self::Other(name, frames, _) => (name, *frames),
        }
    }
}
#[derive(Deserialize)]
pub struct Command {
    pub id: u8,
    pub class: u8,
    /// The command it follows; 255: none.
    pub after: u8,
    /// Direction on a number pad for a fighter who looks right, buttons, flags (1: held).
    pub steps: Vec<(u8, u16, u16)>,
    pub motion: u16,
    /// Stocks of power.
    #[serde(default)]
    pub cost: u16,
    /// The throw that it goes on with.
    pub then: Option<u16>,
}
/// What a hit does.
#[derive(Deserialize, Clone, Copy, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Blow {
    /// 0 any guard, 1 a standing one, 2 a crouching one.
    pub guard: u8,
    /// Where it hits: 0 head, 1 body, 2 legs.
    pub part: u8,
    pub reaction: u8,
    /// 0 a blow, 1 and 3 burning, 4 Kyo's fire, ...: the set of its sound.
    pub of: u8,
    pub damage: u16,
    /// Of a hundred, what a guard lets through.
    pub through: u16,
    pub knock: i16,
    /// What the attacker's gauge gains.
    pub power: u16,
}
impl Blow {
    pub fn hurts(&self) -> bool {
        self.damage > 0 && self.reaction < 255
    }
}
/// What a command's motion goes on with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goes {
    /// With a throw, or the rest of a rush, when it hits, when it reaches one who stands, or when it is hit itself.
    Hit(u16),
    Reach(u16),
    Counter(u16),
    /// With another motion at its end.
    On(u16),
}
/// Frame, whose (0: a common one, else a fighter's number and one), which, and what it knows.
#[derive(Deserialize, Clone, Debug)]
pub struct Effect(pub u16, pub u8, pub u8, pub Vec<f32>);
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Motion {
    /// From this frame, before that one, with these limbs, which of the fighter's blows.
    pub hits: Vec<(u16, u16, u32, usize)>,
    /// How far forward the hips are at each frame (cm); to the side and up only for who is thrown.
    pub path: Vec<i32>,
    pub side: Vec<i32>,
    pub up: Vec<i32>,
    /// Frame, number, loudness in hundredths.
    pub sounds: Vec<(u16, u16, u16)>,
    pub effects: Vec<Effect>,
    /// From this frame, before that one, which limb leaves a trail.
    pub trails: Vec<(u16, u16, u8)>,
    /// From here on the next move may start.
    pub open: Option<u16>,
    /// A throw: the opponent's motions, for a man, a woman and a large one, and when it holds them.
    pub victims: Option<[u16; 3]>,
    pub hold: (u16, u16),
    #[serde(skip)]
    pub goes: Option<Goes>,
    #[serde(skip)]
    pub frames: u16,
}

/// The same numbers for every fighter; their roles were told from their looks.
pub mod shared {
    pub const STANCE: u16 = 0;
    pub const CROUCH: u16 = 5;
    pub const WALK: [u16; 2] = [15, 16];
    pub const RUN: u16 = 18;
    pub const BACKSTEP: u16 = 20;
    pub const SIDESTEP: [u16; 2] = [9, 12];
    pub const ROLL: [u16; 2] = [28, 29];
    /// Before the jump, up, down, over, and on the floor again.
    pub const JUMP: [u16; 5] = [30, 31, 32, 33, 37];
    /// Four strengths of each: hold, stagger, let go.
    pub const GUARD: [u16; 3] = [38, 50, 62];
    /// Head, body, legs: from the weakest.
    pub const STAGGER: [u16; 3] = [120, 127, 134];
    pub const STAGGER_LOW: u16 = 139;
    pub const TRIP: u16 = 138;
    pub const FALL: [u16; 2] = [170, 182];
    pub const LIE: [u16; 2] = [206, 207];
    pub const RISE: [u16; 2] = [112, 117];
    pub const STAND: u16 = 225;
    pub const LOW: u16 = 229;
    pub const AIR: u16 = 233;
    pub const BLOW: [u16; 2] = [241, 242];
    /// Forward and with LK and HK for a sweep.
    pub const HEAVY: [u16; 2] = [244, 245];
    /// With a hand, with a foot, in the air.
    pub const THROW: [u16; 3] = [76, 78, 80];
    /// A throw that is broken: whose it was, and who broke it.
    pub const BROKEN: [u16; 2] = [82, 83];
    /// What a fall goes on with.
    pub fn after(motion: u16) -> u16 {
        match motion {
            170 => 171,
            182 => 183,
            TRIP => 163,
            183 => LIE[1],
            207 => RISE[1],
            206 => RISE[0],
            _ => LIE[0],
        }
    }
}

pub const LP: u16 = 1;
pub const HP: u16 = 2;
pub const LK: u16 = 4;
pub const HK: u16 = 8;
/// Ticks between two steps of a command, for its last direction before the button, and that a charge is held.
const GAP: u16 = 14;
const LATE: u16 = 9;
const CHARGE: u16 = 30;

/// What a player's stick did: directions and for how many ticks, the last is held now.
#[derive(Clone, Default)]
pub struct History(Vec<(u8, u16)>);
impl History {
    pub fn push(&mut self, direction: u8) {
        match self.0.last_mut() {
            Some((d, n)) if *d == direction => *n = n.saturating_add(1),
            _ => self.0.push((direction, 1)),
        }
        if self.0.len() > 24 {
            self.0.remove(0);
        }
    }
    pub fn now(&self) -> u8 {
        self.0.last().map_or(5, |h| h.0)
    }
    pub fn clear(&mut self) {
        let now = self.now();
        self.0 = vec![(now, 1)];
    }
    /// The same direction twice in a row, let go in between.
    pub fn twice(&self, direction: u8) -> bool {
        matches!(self.0[..], [.., (a, x), (5, y), (b, 1)] if a == direction && b == direction && x < GAP && y < GAP)
    }

    fn matches(&self, steps: &[(u8, u16, u16)]) -> bool {
        let Some((last, before)) = steps.split_last() else { return false };
        if before.is_empty() {
            return last.0 == 5 || last.0 == self.now();
        }
        // the last direction may have been left just before the button
        let mut waited = 0;
        let Some(mut at) = self.0.iter().rposition(|&(d, n)| {
            let fits = waited <= LATE && (d == last.0 || last.0 == 5);
            waited = waited.saturating_add(n);
            fits
        }) else {
            return false;
        };
        // since the step before was left: how long this one took counts too
        let mut spent = self.0[at..].iter().fold(0, |n: u16, h| n.saturating_add(h.1));
        for &(direction, _, flags) in before.iter().rev() {
            let charge = flags & 1 != 0;
            // back and down are charged on their diagonals too
            let fits = |d: u8| {
                d == direction
                    || (charge && ((direction == 4 && matches!(d, 1 | 7)) || (direction == 2 && matches!(d, 1 | 3))))
            };
            let mut waited = spent;
            let found = self.0[..at].iter().rposition(|&(d, n)| {
                let near = waited <= GAP && fits(d);
                waited = waited.saturating_add(n);
                near
            });
            let Some(k) = found else { return false };
            at = k;
            spent = self.0[k].1;
            if charge {
                while at > 0 && fits(self.0[at - 1].0) {
                    at -= 1;
                }
                if self.0[at..=k].iter().map(|h| u32::from(h.1)).sum::<u32>() < u32::from(CHARGE) {
                    return false;
                }
            }
        }
        true
    }
}

impl Fighter {
    /// Takes how long the motions are from the costume, which then keeps only those of its own skeleton, and tells what
    /// the commands' motions go on with.
    pub fn prepare(&mut self) {
        for (name, frames) in self.costumes.iter().take(1).flat_map(|c| c.clips.iter().map(Clip::about)) {
            if let Some(n) = name.strip_prefix("motion_").and_then(|n| n.parse().ok()) {
                self.motions.entry(n).or_default().frames = frames as u16;
            }
        }
        self.costumes.iter_mut().for_each(|c| c.clips.retain(|c| matches!(c, Clip::Own(..))));
        let starts: BTreeSet<u16> = self.commands.iter().map(|c| c.motion).collect();
        let thrown: BTreeSet<u16> = self.motions.values().filter_map(|m| m.victims).flatten().collect();
        let effects = |m: u16| {
            let all = self.motion(m).effects.iter().map(|e| harms(self, e, m));
            all.fold((false, false), |a, b| (a.0 || b.0, a.1 || b.1))
        };
        let harm = |m: u16| {
            let x = self.motion(m);
            x.frames > 0 && !thrown.contains(&m) && (!x.hits.is_empty() || x.victims.is_some() || effects(m).0)
        };
        let after = |n: u16| {
            let end = starts.range(n + 1..).next().map_or(n + 8, |e| *e).min(n + 8);
            (n + 1..end).find(|&m| harm(m))
        };
        // the blows that some hit or effect names
        let hits = self.motions.values().flat_map(|m| m.hits.iter().map(|h| h.3));
        let shots = self.motions.iter().flat_map(|(n, m)| m.effects.iter().flat_map(|e| gives(self, e, *n)));
        let named: BTreeSet<usize> = hits.chain(shots).collect();
        let mut goes = vec![];
        for c in &self.commands {
            let (n, m) = (c.motion, self.motion(c.motion));
            let far = m.path.iter().copied().max().unwrap_or(0);
            let (harms, flies) = effects(n);
            let next = match (m.victims, c.then) {
                // what flies away holds nobody
                (Some(_), _) if flies => None,
                (Some(_), _) if harms => Some(Goes::Counter(n)),
                (Some(_), _) if m.hits.is_empty() || c.steps.len() > 4 => Some(Goes::Reach(n)),
                (Some(_), _) => Some(Goes::Hit(n)),
                (None, Some(t)) if !m.hits.is_empty() => Some(Goes::Hit(t)),
                (None, None) if !m.hits.is_empty() && m.hits.iter().all(|h| self.blows[h.3].damage == 0) => {
                    after(n).map(Goes::Hit)
                }
                (None, Some(t)) if !harms => Some(if far < 10 { Goes::Counter(t) } else { Goes::Reach(t) }),
                _ if !harm(n) => after(n).map(Goes::On),
                _ => None,
            };
            let real = m.hits.iter().any(|h| self.blows[h.3].damage > 0);
            // a throw may say as little of its blows
            let throw = match next {
                Some(Goes::Reach(t) | Goes::Counter(t) | Goes::Hit(t)) if self.motion(t).victims.is_some() => Some(t),
                _ => None,
            };
            let real = real || throw.is_some_and(|t| !self.motion(t).hits.is_empty() || effects(t).0);
            let silent = !harms && !real && c.class > 7 && (next.is_none() || throw.is_some());
            goes.push((n, next, flies, throw, if silent { self.slots(n, &named, throw.is_some()) } else { vec![] }));
        }
        // a hit that is out only as its motion ends belongs to the one after it, which the move goes on with
        let late: Vec<_> = starts
            .iter()
            .filter(|n| !starts.contains(&(**n + 1)) && self.motion(**n + 1).frames > 0)
            .filter(|n| self.motion(**n).hits.iter().map(|h| h.0).min().is_some_and(|h| h >= self.motion(**n).frames))
            .copied()
            .collect();
        for n in late {
            let hits = std::mem::take(&mut self.motions.entry(n).or_default().hits);
            self.motions.entry(n).or_default().goes = Some(Goes::On(n + 1));
            let next = self.motions.entry(n + 1).or_default();
            if next.hits.is_empty() {
                next.hits = hits.into_iter().map(|h| (1, next.frames, h.2, h.3)).collect();
            }
        }
        for (n, next, flies, throw, own) in goes {
            let m = self.motions.entry(n).or_default();
            m.goes = m.goes.or(next);
            if flies {
                m.victims = None;
            }
            if !own.is_empty() {
                let m = self.motions.entry(throw.unwrap_or(n)).or_default();
                let part = if throw.is_some() { m.frames * 2 / 3 } else { m.frames / 3 };
                let at = m.effects.iter().find(|e| e.1 > 0).map_or(part, |e| e.0);
                m.hits = (0..).zip(own).map(|(k, b)| (at + 8 * k, at + 8 * k + 6, 0, b)).collect();
            }
        }
    }

    pub fn motion(&self, m: u16) -> &Motion {
        static NONE: std::sync::LazyLock<Motion> = std::sync::LazyLock::new(Motion::default);
        self.motions.get(&m).unwrap_or(&NONE)
    }

    /// A special move has places of its own in the list of blows, by its motion's number. What is there and no hit or effect
    /// names belongs to a move whose effect does not say what it gives; places that nobody filled are all alike.
    /// `throw`: which hurts even so.
    fn slots(&self, motion: u16, named: &BTreeSet<usize>, throw: bool) -> Vec<usize> {
        let (first, count) = match motion {
            309..=348 => (78 + (motion - 309), 5 - (motion - 309) % 5),
            351..=358 => (124, 5),
            359..=390 => (129 + (motion - 359) / 8 * 5, 5),
            _ => return vec![],
        };
        let filled = |&b: &usize| {
            self.blows.get(b).is_some_and(|x| x.hurts() && (x.damage, x.reaction) != (10, 0)) && !named.contains(&b)
        };
        let first = usize::from(first);
        let all: Vec<_> = (first..first + usize::from(count)).filter(filled).collect();
        if all.is_empty() && throw && first < self.blows.len() { vec![first] } else { all }
    }
    /// Whether the motion, or what it goes on with, is for one who stands far away.
    pub fn reaches(&self, m: u16) -> bool {
        let far = |m: u16| {
            let x = self.motion(m);
            x.path.iter().any(|p| *p > 200) || x.effects.iter().any(|e| harms(self, e, m).1)
        };
        far(m) || matches!(self.motion(m).goes, Some(Goes::On(n)) if far(n))
    }

    /// The command of these buttons: the one with most steps and buttons. `during`: the command that runs now.
    /// shortcut: commands with buttons in the middle and those of the program's own states (from 128 on) are left out;
    /// add them when a fighter is found to need one.
    pub fn find(&self, stick: &History, buttons: u16, during: Option<u8>, stocks: u16) -> Option<&Command> {
        self.commands
            .iter()
            .filter(|c| c.after == 255 || during == Some(c.after))
            .filter(|c| c.cost <= stocks)
            .filter(|c| {
                let (last, before) = c.steps.split_last().map_or((0, &[][..]), |(l, b)| (l.1, b));
                last != 0 && buttons & last == last && before.iter().all(|s| s.1 == 0) && stick.matches(&c.steps)
            })
            .max_by_key(|c| (c.after != 255, c.steps.len(), c.steps.last().map_or(0, |s| s.1.count_ones())))
    }
}
