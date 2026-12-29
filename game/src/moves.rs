//! The disc's own commands and hits (the converter's moves.rs), and the choice of a move from what a player pressed.
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize)]
pub struct Fighter {
    pub name: String,
    pub costumes: Vec<Costume>,
    #[serde(default)]
    pub body: Body,
    pub commands: Vec<Command>,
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
    pub clips: Vec<(String, f32)>,
    #[serde(default)]
    pub cloth: Vec<crate::cloth::Item>,
    #[serde(default)]
    pub balls: Vec<crate::cloth::Ball>,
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
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Motion {
    /// 0 any guard, 1 a standing one, 2 a crouching one.
    pub guard: u8,
    /// Where it hits: 0 head, 1 body, 2 legs.
    pub part: u8,
    pub reaction: u8,
    pub damage: u16,
    pub knock: u16,
    /// What the attacker's gauge gains.
    pub power: u16,
    /// From this frame, before that one, with these limbs.
    pub hits: Vec<(u16, u16, u32)>,
    /// How far forward the hips are at each frame (cm).
    pub path: Vec<i32>,
    pub sounds: Vec<(u16, u16)>,
    pub effect: Option<u16>,
    /// From here on the next move may start.
    pub open: Option<u16>,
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
    pub const THROW: [u16; 2] = [244, 245];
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
    pub fn motion(&self, m: u16) -> &Motion {
        static NONE: std::sync::LazyLock<Motion> = std::sync::LazyLock::new(Motion::default);
        self.motions.get(&m).unwrap_or(&NONE)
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

impl Command {
    /// A grab: a half circle or more whose motion has no hits and no effect of its own.
    /// shortcut: told by its looks, so a counter may pass for one; read it from the program's functions when they are decoded.
    pub fn grabs(&self, m: &Motion) -> bool {
        self.steps.len() >= 5 && m.hits.is_empty() && m.effect.is_none()
    }
}
