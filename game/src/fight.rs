//! 60 Hz matches of two to four. All players are resolved against the same positions, so attacks can trade. A match goes
//! on from its own state and the pads alone: computers joined in a room play the same one.
//!
//! The disc says what a command starts, when and for how much it hits, how it is guarded, how far it carries, how long
//! staggers last (their motions' lengths), where and when projectiles start and how fast they are, how the opponent of a
//! throw moves, each fighter's life, speed and jumps, what a super costs and how a combo's damage falls. Estimated here:
//! reach, what a guarded hit gives, and which moves may interrupt which. The disc has only matches of two at a time: what
//! three and four do is this pak's own.
use crate::{
    moves::{Blow, Fighter, Goes, HK, HP, History, LK, LP, Motion, shared as m},
    shots::Shot,
};
use glam::Vec2;
use kumite_sdk::{Input, Key, button::*};
use std::cmp::Ordering;

pub mod guest;

pub const CLOCK: u16 = 60 * 60;
pub const POWER: u16 = 300;
pub const STOCK: u16 = 100;
const READY: u16 = 90;
pub const RADIUS: f32 = 5.2;
/// How far apart the players can be.
const FAR: f32 = 10.;
/// The ring for more than two, so that the picture holds them all.
const CROWD: f32 = 3.9;
/// The hits after which nobody can go on with a combo in a match of more than two: together they would never let one down.
const ENOUGH: u8 = 6;
const APART: f32 = 0.62;
/// A combo's first, second.. different move does this much of its damage.
const SCALE: [f32; 5] = [1., 0.85, 0.7, 0.55, 0.4];
const COUNTER: f32 = 1.25;
/// So long a plain throw can be broken.
const BREAK: u16 = 9;
/// What draws down who is knocked off the feet.
const PULL: f32 = 0.0083;

/// Left and right at once, as no stick does: the guard button where only the pad's first bits are carried.
pub const BOTH: u16 = LEFT | RIGHT;
pub const GUARD: u16 = TARGET | SHOULDERS[3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Arcade,
    Solo,
    Versus,
    Practice,
    Demo,
    /// Up to four, here or in a room.
    Party,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Idle,
    Walk,
    Run,
    Crouch,
    Guard,
    Jump,
    Land,
    Dodge,
    Attack,
    AirAttack,
    Blocked,
    Hit,
    /// Knocked off the feet, in the air.
    Launched,
    /// The rest of a fall, lying, and getting up.
    Down,
    /// In the hands of who throws it, or on the way from there.
    Held,
    Win,
}
use Action::*;

/// Of who is thrown: by whom, where that one's motion started and which way it looks, and how far off the start was.
#[derive(Clone, Copy, Debug)]
pub struct Hold {
    pub by: usize,
    pub from: Vec2,
    pub face: Vec2,
    slip: Vec2,
    /// It goes on at least until this frame of its own.
    until: u16,
    /// The last blow it had.
    last: Option<Blow>,
}
/// A sound to play now: whose, which, how loud.
pub type Cue = (usize, u16, f32);

/// A move to start as soon as it can.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Choice {
    motion: u16,
    class: u8,
    id: Option<u8>,
    cost: u16,
    follows: bool,
    buttons: u16,
}

#[derive(Clone)]
pub struct Player {
    pub fighter: usize,
    /// The opponent it looks at.
    pub foe: usize,
    /// Whether that one is to the right in the picture.
    right: bool,
    /// Held still by a hit, in a match of more than two.
    hold: u8,
    pub pos: Vec2,
    /// Above the floor.
    pub height: f32,
    pub face: Vec2,
    /// In tenths, as damage is.
    pub hp: u16,
    pub life: u16,
    /// The life that the bar still shows.
    pub shown: u16,
    pub power: u16,
    pub action: Action,
    pub motion: u16,
    pub frame: u16,
    pub combo: u8,
    chain: u8,
    /// The moves of the combo it is caught in.
    taken: Vec<u16>,
    /// Its hits, whoever they are from.
    caught: u8,
    /// The jump: over which way, from a run.
    leap: (f32, bool),
    pull: f32,
    rise: f32,
    drift: Vec2,
    push: Vec2,
    class: u8,
    id: Option<u8>,
    /// The motion goes on from where the one before ended.
    follows: bool,
    /// It is in the rest of a rush whose start hit: nothing gets out of its way.
    rushes: bool,
    /// Whom it throws.
    pub holds: Option<usize>,
    pub held: Option<Hold>,
    /// The motion started since its last frame was played.
    fresh: bool,
    /// The hits of this move that each player has had.
    struck: [u32; 4],
    connected: bool,
    juggled: u8,
    stick: History,
    /// Buttons pressed lately, to take two for one press.
    pressed: (u16, u8),
    buffer: Option<(Choice, u8)>,
    guard: bool,
}

impl Player {
    fn new(all: &[Fighter], fighter: usize, pos: Vec2) -> Self {
        let life = all[fighter].body.life * 10;
        Self {
            fighter,
            foe: 0,
            right: true,
            hold: 0,
            pos,
            height: 0.,
            face: (-pos).normalize_or(Vec2::X),
            hp: life,
            life,
            shown: life,
            power: 0,
            action: Idle,
            motion: m::STANCE,
            frame: 0,
            combo: 0,
            chain: 0,
            taken: vec![],
            caught: 0,
            leap: (0., false),
            pull: 0.,
            rise: 0.,
            drift: Vec2::ZERO,
            push: Vec2::ZERO,
            class: 0,
            id: None,
            follows: false,
            rushes: false,
            holds: None,
            held: None,
            fresh: true,
            struck: [0; 4],
            connected: false,
            juggled: 0,
            stick: History::default(),
            pressed: (0, 0),
            buffer: None,
            guard: false,
        }
    }
    fn set(&mut self, action: Action, motion: u16) {
        if self.action != action || self.motion != motion {
            self.start(action, motion);
        }
    }
    fn start(&mut self, action: Action, motion: u16) {
        self.action = action;
        self.motion = motion;
        self.frame = 0;
        self.struck = [0; 4];
        self.connected = false;
        self.follows = false;
        self.rushes = false;
        self.holds = None;
        self.held = None;
        self.fresh = true;
        self.id = None;
        self.class = 0;
    }
    pub fn alive(&self) -> bool {
        self.hp > 0
    }
    #[cfg(test)]
    pub fn begin(&mut self, motion: u16, class: u8, air: bool) {
        self.start(if air { AirAttack } else { Attack }, motion);
        (self.class, self.height, self.rise) = (class, if air { 0.6 } else { 0. }, 0.);
    }
    fn free(&self) -> bool {
        matches!(self.action, Idle | Walk | Run | Crouch | Guard)
    }
    fn airborne(&self) -> bool {
        matches!(self.action, Jump | AirAttack | Launched)
    }
    /// Whether a hand can take hold of it: it stands, or jumps as who throws does.
    fn within_reach(&self, pos: Vec2, height: f32, reach: f32) -> bool {
        let there = if height > 0. {
            matches!(self.action, Jump | AirAttack) && (self.height - height).abs() < 0.8
        } else {
            self.height == 0. && !matches!(self.action, Hit | Blocked | Down | Held | Dodge | Win) && !self.airborne()
        };
        there && self.alive() && self.pos.distance(pos) < reach
    }
    /// Whether the motion goes round until something else starts.
    pub fn looped(&self) -> bool {
        matches!(self.action, Idle | Walk | Run | Crouch | Guard) || m::LIE.contains(&self.motion)
    }
    fn untouchable(&self) -> bool {
        matches!(self.action, Down | Held)
            || self.holds.is_some()
            || (self.action == Launched && self.juggled > 3)
            || (self.action == Dodge && self.frame < 22)
    }
    fn launch(&mut self, up: f32, push: Vec2, hard: bool) {
        self.start(Launched, m::FALL[usize::from(hard)]);
        self.rise = up;
        self.pull = PULL;
        self.drift = push;
        self.push = Vec2::ZERO;
        self.juggled += 1;
    }

    fn choose(&self, f: &Fighter, near: bool) -> Option<Choice> {
        let (buttons, way) = (self.pressed.0, self.stick.now());
        let plain = |motion| Choice { motion, class: 0, id: None, cost: 0, follows: false, buttons };
        let first = [LP, HP, LK, HK].iter().position(|b| buttons & b != 0)? as u16;
        let blow = buttons & (HP | HK) == HP | HK;
        let throws = near && matches!(way, 4 | 6) && buttons & (HP | HK) != 0;
        if self.airborne() {
            if throws && f.motion(m::THROW[2]).victims.is_some() {
                return Some(plain(m::THROW[2]));
            }
            return Some(plain(if blow { m::BLOW[1] } else { m::AIR + first }));
        }
        if self.action == Dodge && m::SIDESTEP.contains(&self.motion) {
            return Some(plain(m::HEAVY[usize::from(buttons & (LK | HK) != 0)]));
        }
        let command = f.find(&self.stick, buttons, self.id, self.power / STOCK);
        if let Some(c) = command.filter(|c| !throws || c.steps.len() > 1) {
            return Some(Choice {
                motion: c.motion,
                class: c.class.max(1),
                id: Some(c.id),
                cost: c.cost,
                follows: c.after != 255,
                buttons,
            });
        }
        Some(if buttons & (LP | LK) == LP | LK {
            plain(match way {
                3 | 6 | 9 => m::ROLL[0],
                1 | 4 | 7 => m::ROLL[1],
                2 => m::SIDESTEP[1],
                _ => m::SIDESTEP[0],
            })
        } else if blow {
            plain(m::BLOW[0])
        } else if throws {
            plain(m::THROW[usize::from(buttons & HK != 0)])
        } else {
            plain(first + if way <= 3 { m::LOW } else { m::STAND })
        })
    }

    /// Takes what is pressed into the buffer; also while a hit holds both still.
    fn read(&mut self, f: &Fighter, pad: u16, press: u16, right: bool, near: bool, frozen: bool) {
        let held = |b| i8::from(pad & b != 0);
        let x = (held(RIGHT) - held(LEFT)) * if right { 1 } else { -1 };
        self.stick.push((5 + x + 3 * (held(UP) - held(DOWN))) as u8);
        self.guard = pad & GUARD != 0 || pad & BOTH == BOTH;
        self.pressed = match self.pressed {
            (b, n) if n > 0 => (b, n - 1),
            _ => (0, 0),
        };
        if press & 15 != 0 {
            self.pressed = (self.pressed.0 | (press & 15), 4);
            if let Some(c) = self.choose(f, near) {
                self.buffer = Some((c, 8));
            }
        } else if !frozen {
            self.buffer = self.buffer.filter(|b| b.1 > 1).map(|(c, n)| (c, n - 1));
        }
    }

    fn may(&self, now: &Motion, next: &Choice) -> bool {
        match self.action {
            _ if self.holds.is_some() => false,
            Dodge => m::HEAVY.contains(&next.motion) && self.frame >= 8,
            Attack => {
                self.frame >= now.open.unwrap_or(now.frames)
                    || (next.follows && self.frame > 4)
                    || (self.connected && next.class > self.class)
                    // both buttons of two were not down in the same tick
                    || (self.frame <= 4 && self.class == 0 && next.buttons.count_ones() > 1)
            }
            Jump => self.motion != m::JUMP[0],
            _ => self.free(),
        }
    }

    fn advance(&mut self, f: &Fighter, toward: Vec2, danger: bool) {
        if self.action == Held {
            return;
        }
        let now = f.motion(self.motion);
        self.frame = self.frame.saturating_add(1);
        self.pos += self.push;
        self.push *= 0.8;
        if let Some((c, _)) = self.buffer
            && self.may(now, &c)
        {
            self.buffer = None;
            let air = self.airborne();
            if !air {
                self.face = toward;
            }
            let dodge = [m::ROLL, m::SIDESTEP].concat().contains(&c.motion);
            self.start(
                if dodge {
                    Dodge
                } else if air {
                    AirAttack
                } else {
                    Attack
                },
                c.motion,
            );
            (self.class, self.id) = (c.class, c.id);
            if c.class > 7 {
                self.stick.clear();
            }
            self.power = self.power.saturating_sub(c.cost * STOCK);
        }
        let now = f.motion(self.motion);
        let over = self.frame >= now.frames.max(1);
        if (matches!(self.action, Attack | Dodge) || m::BROKEN.contains(&self.motion)) && !over {
            let at =
                |i: u16| now.path.get(i as usize).copied().unwrap_or_else(|| now.path.last().copied().unwrap_or(0));
            let rest = f.motion(m::STANCE).path.first().copied().unwrap_or(0);
            let first = self.frame <= 1 && !self.follows;
            let step = at(self.frame) - if first { rest } else { at(self.frame.saturating_sub(1)) };
            self.pos += self.face * (step as f32 * 0.01);
            if let Some(k) = m::SIDESTEP.iter().position(|&s| s == self.motion) {
                self.pos += self.face.perp() * [-0.032, 0.032][k];
            }
        }
        match self.action {
            // who throws in the air stays there until it is done
            AirAttack if self.holds.is_some() => {
                if over {
                    self.start(Jump, m::JUMP[2]);
                    self.drift = Vec2::ZERO;
                }
            }
            Jump | AirAttack | Launched => {
                if self.motion == m::JUMP[0] {
                    // let go before the feet leave the floor, it is a short one
                    if self.frame >= 4 {
                        let (over, ran) = self.leap;
                        let short = self.stick.now() < 7;
                        let [forward, up, pull] = f.body.jumps[match (ran, short) {
                            (false, false) => 0,
                            (false, true) => 1,
                            (true, true) => 2,
                            (true, false) => 3,
                        }];
                        self.start(Jump, m::JUMP[if over != 0. { 3 } else { 1 }]);
                        self.drift = self.face * (over * forward * if over < 0. { 0.0075 } else { 0.01 });
                        // up * n - 1.5 * pull * n * n after n ticks
                        self.pull = pull * 0.03;
                        self.rise = up * 0.01 - self.pull * 0.5;
                    }
                    return;
                }
                self.pos += self.drift;
                self.height += self.rise;
                self.rise -= self.pull;
                if self.motion == m::JUMP[1] && self.rise < 0. {
                    self.start(Jump, m::JUMP[2]);
                }
                if self.height <= 0. && self.rise < 0. {
                    self.height = 0.;
                    if self.action == Launched {
                        self.start(Down, m::after(self.motion));
                    } else {
                        self.start(Land, m::JUMP[4]);
                    }
                }
            }
            Down => {
                // a trip's fall belongs to its motion; who has no life left stays on the floor
                let wait = if m::LIE.contains(&self.motion) { 14 } else { now.frames };
                if self.frame >= wait && !(self.hp == 0 && m::LIE.contains(&self.motion)) {
                    if m::RISE.contains(&self.motion) {
                        self.juggled = 0;
                        self.start(Idle, m::STANCE);
                    } else {
                        self.start(Down, m::after(self.motion));
                    }
                }
            }
            Win | Held => {}
            Attack if over && matches!(now.goes, Some(Goes::On(_))) => {
                if let Some(Goes::On(next)) = now.goes {
                    let (class, id) = (self.class, self.id);
                    self.start(Attack, next);
                    (self.class, self.id, self.follows) = (class, id, true);
                }
            }
            Attack | Dodge | Land | Hit | Blocked => {
                if over {
                    self.juggled = 0;
                    self.start(Idle, m::STANCE);
                }
            }
            _ => {
                self.face = toward;
                let way = self.stick.now();
                let back = matches!(way, 1 | 4 | 7);
                if self.guard || (back && way != 7 && danger) {
                    self.set(Guard, m::GUARD[if way <= 3 { 2 } else { 0 }]);
                } else if way >= 7 {
                    let x = [-1., 0., 1.][usize::from(way - 7)];
                    self.leap = (x, self.action == Run && x > 0.);
                    self.start(Jump, m::JUMP[0]);
                } else if way <= 3 {
                    self.set(Crouch, m::CROUCH);
                } else if self.stick.twice(4) {
                    self.start(Dodge, m::BACKSTEP);
                } else if way == 6 && (self.action == Run || self.stick.twice(6)) {
                    self.set(Run, m::RUN);
                    self.pos += self.face * (f.body.speed * 0.02);
                } else if way != 5 {
                    self.set(Walk, m::WALK[usize::from(back)]);
                    self.pos += self.face * (f.body.speed * if back { -0.005 } else { 0.005 });
                } else {
                    self.set(Idle, m::STANCE);
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct Impact {
    pub point: Vec2,
    pub height: f32,
    pub blocked: bool,
    /// What the blow was of ([`Blow::of`]).
    pub of: u8,
    pub age: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    First,
    Counter,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ready(u16),
    Play,
    Result(u16),
}

#[derive(Clone)]
pub struct Fight {
    pub mode: Mode,
    pub players: Vec<Player>,
    /// The first and the third against the second and the fourth.
    pub teams: bool,
    /// The seats that people play in a [`Mode::Party`].
    pub humans: usize,
    /// From the left of the picture to the right; it turns as the players go round each other.
    pub line: Vec2,
    pub shots: Vec<Shot>,
    /// Of each side ([`Fight::side`]).
    pub wins: Vec<u8>,
    pub phase: Phase,
    pub time: u16,
    pub paused: bool,
    pub impact: Option<Impact>,
    /// What to tell about whose last hit, and since when.
    pub note: Option<(Note, usize, u8)>,
    first: bool,
    pub round: u16,
    pub ticks: u32,
    pub cues: Vec<Cue>,
    previous: [u16; 4],
    freeze: u8,
    quiet: u16,
    pub seed: u32,
    cpu: [u16; 4],
    think: [u8; 4],
}

#[derive(PartialEq, Eq, Debug)]
pub enum Event {
    None,
    Hit(usize),
    Finish(usize),
    Continue,
    Leave,
}

/// Sounds of a blow that is guarded; those of one that hits are in the set of what it is of, from the weakest.
const GUARDED: [u16; 2] = [0x8005, 0x8006];
const STRUCK: [u16; 4] = [2, 3, 1, 4];
/// How many sounds that set has.
fn sounds(of: u8) -> u16 {
    match of {
        0 | 1 => 4,
        4 | 8 | 12 => 2,
        3 | 7 => 1,
        _ => 0,
    }
}

/// How a blow is given.
#[derive(Clone, Copy, PartialEq, Eq)]
enum By {
    Limb,
    Shot,
}

impl Fight {
    pub fn new(all: &[Fighter], mode: Mode, ids: [usize; 2]) -> Self {
        Self::among(all, mode, &ids, false)
    }
    /// Two to four; `teams` is for four.
    pub fn among(all: &[Fighter], mode: Mode, ids: &[usize], teams: bool) -> Self {
        let places: [[f32; 2]; 4] = match (ids.len(), teams) {
            (..=2, _) => [[-1.2, 0.], [1.2, 0.], [0.; 2], [0.; 2]],
            (3, _) => [[-1.8, 0.8], [1.8, 0.8], [0., -1.9], [0.; 2]],
            (_, true) => [[-1.6, 0.9], [1.6, 0.9], [-1.6, -0.9], [1.6, -0.9]],
            _ => [[-2., 0.6], [2., -0.6], [-0.6, -2.], [0.6, 2.]],
        };
        let teams = teams && ids.len() == 4;
        let mut fight = Self {
            mode,
            players: ids.iter().zip(places).map(|(&id, at)| Player::new(all, id, at.into())).collect(),
            teams,
            humans: 1,
            line: Vec2::X,
            shots: vec![],
            phase: if mode == Mode::Practice { Phase::Play } else { Phase::Ready(READY) },
            wins: vec![0; if teams { 2 } else { ids.len() }],
            time: CLOCK,
            paused: false,
            impact: None,
            note: None,
            first: false,
            round: 1,
            ticks: 0,
            cues: vec![],
            previous: [0; 4],
            freeze: 0,
            quiet: 0,
            seed: 9029,
            cpu: [0; 4],
            think: [0; 4],
        };
        for i in 0..fight.players.len() {
            fight.look(i);
        }
        fight
    }
    /// The same players from the start.
    fn again(&self, all: &[Fighter]) -> Self {
        let ids: Vec<_> = self.players.iter().map(|p| p.fighter).collect();
        Self { humans: self.humans, seed: self.seed, ..Self::among(all, self.mode, &ids, self.teams) }
    }
    pub fn side(&self, i: usize) -> usize {
        if self.teams { i % 2 } else { i }
    }
    /// Whether nothing hits player j now.
    fn spared(&self, j: usize) -> bool {
        let p = &self.players[j];
        let enough = self.players.len() > 2 && !p.taken.is_empty() && p.caught >= ENOUGH;
        enough || p.untouchable() || !p.alive()
    }
    fn against(&self, i: usize, j: usize) -> bool {
        self.side(i) != self.side(j)
    }
    /// Turns to another opponent when this one is out or, between moves, clearly farther away.
    fn look(&mut self, i: usize) {
        let me = &self.players[i];
        let gap = |j: usize| self.players[j].pos.distance(me.pos);
        let foes = (0..self.players.len()).filter(|&j| self.against(i, j) && self.players[j].alive());
        let Some(next) = foes.min_by(|&a, &b| gap(a).total_cmp(&gap(b))) else {
            // nobody is left: only a foe of the other side will do
            if !self.against(i, me.foe) {
                self.players[i].foe = usize::from(i == 0);
            }
            return;
        };
        let fits = self.against(i, me.foe) && self.players[me.foe].alive();
        let foe = if fits && !(me.free() && gap(next) < gap(me.foe) * 0.7) { me.foe } else { next };
        // one behind the other, neither is to the right: it stays as it was
        let across = (self.players[foe].pos - me.pos).normalize_or_zero().dot(self.line);
        let crowd = self.players.len() > 2;
        let right = if crowd && across.abs() < 0.2 && fits && foe == me.foe { me.right } else { across > 0. };
        let me = &mut self.players[i];
        (me.foe, me.right) = (foe, right);
    }
    /// The side with the greatest share of its life left, if there is one.
    pub fn winner(&self) -> Option<usize> {
        let mut shares = vec![0u64; self.wins.len()];
        for (i, p) in self.players.iter().enumerate() {
            shares[self.side(i)] += u64::from(p.hp) * 1_000_000_000 / u64::from(p.life);
        }
        let best = *shares.iter().max()?;
        let mut first = (0..shares.len()).filter(|&i| shares[i] == best);
        let i = first.next()?;
        first.next().is_none().then_some(i)
    }
    /// What all computers in a room must agree on.
    pub fn hash(&self) -> u32 {
        let mut hash = 2166136261u32 ^ self.seed ^ u32::from(self.time) ^ (self.ticks << 16);
        for p in &self.players {
            let place = [p.pos.x.to_bits(), p.pos.y.to_bits(), p.height.to_bits()];
            let state = [u32::from(p.hp) << 16 | u32::from(p.power), u32::from(p.motion) << 16 | u32::from(p.frame)];
            for word in place.into_iter().chain(state) {
                hash = (hash ^ word).wrapping_mul(16777619).rotate_left(5);
            }
        }
        hash
    }
    pub fn finished(&self) -> bool {
        self.wins.contains(&2)
    }
    fn random(&mut self, below: u32) -> u32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 16) % below
    }

    /// The computer's pad; its moves go straight to the buffer.
    fn ai(&mut self, all: &[Fighter], i: usize) -> u16 {
        if self.think[i] > 0 {
            self.think[i] -= 1;
            return self.cpu[i];
        }
        let r = self.random(100);
        self.think[i] = 7 + (r % 11) as u8;
        let a = &self.players[i];
        let b = &self.players[a.foe];
        let gap = a.pos.distance(b.pos);
        let (toward, away) = if a.right { (RIGHT, LEFT) } else { (LEFT, RIGHT) };
        let coming =
            self.shots.iter().any(|s| !s.blows.is_empty() && self.against(s.owner, i) && s.pos.distance(a.pos) < 2.);
        let attacked = coming || (gap < 2. && matches!(b.action, Attack | AirAttack));
        let open = b.free() || matches!(b.action, Hit | Launched);
        self.cpu[i] = match r {
            0..=44 if attacked => away | if r.is_multiple_of(3) { DOWN } else { 0 },
            0..=54 if gap > 1.4 => toward,
            55..=61 if gap > 1.4 => toward | UP,
            62..=67 => away,
            68..=71 => DOWN,
            _ => 0,
        };
        let (power, free) = (a.power, a.free() || (a.action == Attack && a.connected));
        if free && open && !attacked && (r >= 72 || gap < 1.4) {
            let f = &all[a.fighter];
            let far = gap > 1.7;
            let close = gap < 0.95 && b.height == 0.;
            let list: Vec<Choice> = f
                .commands
                .iter()
                .filter(|c| c.after == 255 && c.cost <= power / STOCK)
                .filter(|c| !far || f.reaches(c.motion))
                .map(|c| Choice {
                    motion: c.motion,
                    class: c.class.max(1),
                    id: Some(c.id),
                    cost: c.cost,
                    follows: false,
                    buttons: 0,
                })
                .collect();
            let plain = |motion| Choice { motion, class: 0, id: None, cost: 0, follows: false, buttons: 0 };
            let pick = self.random(list.len().max(1) as u32 * 2) as usize;
            let normal = match self.random(10) as u16 {
                n @ 0..8 => plain(m::STAND + n),
                n if close => plain(m::THROW[usize::from(n - 8)]),
                n => plain(m::HEAVY[usize::from(n - 8)]),
            };
            let choice = list.get(pick).copied().or((!far).then_some(normal));
            self.players[i].buffer = choice.map(|c| (c, 8));
        }
        self.cpu[i]
    }

    fn space(&mut self) {
        let n = self.players.len();
        let passes = |p: &Player| {
            matches!(p.action, Down | Held) || p.holds.is_some() || (p.action == Dodge && m::ROLL.contains(&p.motion))
        };
        for i in 0..n {
            for j in i + 1..n {
                let (left, right) = self.players.split_at_mut(j);
                let (a, b) = (&mut left[i], &mut right[0]);
                if (a.height - b.height).abs() > 1.1 || passes(a) || passes(b) {
                    continue;
                }
                let between = b.pos - a.pos;
                let axis = between.normalize_or(self.line);
                let push = (APART - between.length()).max(0.) * 0.5;
                a.pos -= axis * push;
                b.pos += axis * push;
            }
        }
        if let [a, b] = &mut self.players[..] {
            // neither leaves the picture
            let between = b.pos - a.pos;
            let axis = between.normalize_or(self.line) * (between.length() - FAR).max(0.) * 0.5;
            a.pos += axis;
            b.pos -= axis;
        }
        let ring = if n > 2 { CROWD } else { RADIUS };
        for p in &mut self.players {
            p.pos = p.pos.clamp_length_max(ring);
        }
        self.turn();
    }

    /// The picture turns with the players, but not round when one passes the other. With more than two it turns slowly to
    /// where they stand farthest apart.
    fn turn(&mut self) {
        let (now, speed) = if let [a, b] = &self.players[..] {
            let between = b.pos - a.pos;
            if between.length() <= 0.4 {
                return;
            }
            (between.normalize_or(self.line), 0.25)
        } else {
            let there: Vec<_> = self.players.iter().filter(|p| p.alive()).map(|p| p.pos).collect();
            let mid = there.iter().sum::<Vec2>() / there.len().max(1) as f32;
            let pulled = there.iter().map(|&p| (p - mid) * (p - mid).dot(self.line)).sum::<Vec2>();
            (pulled.normalize_or(self.line), 0.02)
        };
        let now = if now.dot(self.line) < 0. { -now } else { now };
        self.line = self.line.lerp(now, speed).normalize_or(self.line);
    }

    /// A hit holds both still; with only two of them, the whole match.
    fn stop(&mut self, i: usize, j: usize, ticks: u8) {
        if self.players.len() == 2 {
            self.freeze = ticks;
        } else {
            self.players[i].hold = ticks;
            self.players[j].hold = ticks;
        }
    }

    /// Player j loses what the blow takes, less the further into a combo it is. Whether it was a counter is told by the caller.
    fn hurt(&mut self, [i, j]: [usize; 2], blow: &Blow, motion: u16, counter: bool) {
        self.quiet = 0;
        let b = &mut self.players[j];
        b.caught = if b.taken.is_empty() { 1 } else { b.caught.saturating_add(1) };
        let combo = b.caught;
        let nth = b.taken.iter().position(|&u| u == motion).unwrap_or_else(|| {
            b.taken.push(motion);
            b.taken.len() - 1
        });
        let a = &mut self.players[i];
        a.combo = combo;
        a.chain = 60;
        a.power = (a.power + blow.power).min(POWER);
        let part = SCALE[nth.min(4)] * if counter { COUNTER } else { 1. };
        let tenths = ((f32::from(blow.damage) * 10. * part) as u16).max(u16::from(blow.damage > 0));
        if !self.first || counter {
            self.note = Some((if self.first { Note::Counter } else { Note::First }, i, 0));
        }
        self.first = true;
        let b = &mut self.players[j];
        b.hp = b.hp.saturating_sub(tenths);
        if self.mode == Mode::Practice {
            b.hp = b.hp.max(1);
        }
        b.power = (b.power + tenths / 20).min(POWER);
        let who = self.players[i].fighter;
        let strength = usize::from(blow.reaction / 3).min(3).max(usize::from(blow.damage / 7).min(3));
        let (set, count) = if sounds(blow.of) > 0 { (u16::from(blow.of), sounds(blow.of)) } else { (0, 4) };
        let n = if count == 4 { STRUCK[strength] } else { 1 + strength as u16 * count / 4 };
        self.cues.push((who, 0x8000 | set << 8 | n, 1.));
    }

    /// One blow of player i's `motion` on player j; it goes along `way`.
    fn strike(&mut self, all: &[Fighter], [i, j]: [usize; 2], blow: &Blow, motion: u16, way: Vec2, by: By) -> Event {
        let f = &all[self.players[j].fighter];
        let b = &mut self.players[j];
        // who waits for a blow takes the hand that gives it
        if let (Attack, By::Limb, Some(Goes::Counter(throw))) = (b.action, by, f.motion(b.motion).goes)
            && (2..=f.motion(b.motion).frames * 2 / 3).contains(&b.frame)
        {
            self.seize(all, [j, i], throw);
            return Event::Hit(i);
        }
        let level = usize::from(blow.reaction / 3).min(3) as u16;
        let low = b.stick.now() <= 3;
        let ready = b.free() || b.action == Blocked;
        let back = matches!(b.stick.now(), 1 | 4) || b.guard;
        let right = match blow.guard {
            1 => !low,
            2 => low,
            _ => true,
        };
        let blocked = ready && back && right;
        let knock = way * (f32::from(blow.knock) * 0.01);
        let height = if b.height > 0.2 { b.height + 0.8 } else { [1.45, 1.1, 0.4][usize::from(blow.part.min(2))] };
        self.impact = Some(Impact { point: b.pos - way * 0.2, height, blocked, of: blow.of, age: 0 });
        self.quiet = 0;
        b.buffer = None;
        if blocked {
            let base = m::GUARD[if low { 2 } else { usize::from(blow.part.min(1)) }];
            b.start(Blocked, base + 3 * level + 1);
            b.push = knock * 0.12;
            // a hundredth of what it takes is a tenth of what the bar counts
            let through = u32::from(blow.damage) * u32::from(blow.through) / 10;
            b.hp = b.hp.saturating_sub(through as u16).max(1);
            let who = b.fighter;
            self.stop(i, j, 4);
            self.cues.push((who, GUARDED[usize::from(blow.damage >= 10)], 1.));
            self.players[i].power = (self.players[i].power + 3).min(POWER);
            return Event::None;
        }
        let counter = matches!(b.action, Attack | AirAttack);
        self.hurt([i, j], blow, motion, counter);
        self.react(j, blow, knock);
        self.stop(i, j, if blow.damage >= 14 { 9 } else { 6 });
        Event::Hit(j)
    }

    /// What the blow does to who has it.
    fn react(&mut self, j: usize, blow: &Blow, knock: Vec2) {
        let b = &mut self.players[j];
        let level = usize::from(blow.reaction / 3).min(3) as u16;
        let crouched = b.action == Crouch;
        let hard = blow.reaction >= 28;
        if b.hp == 0 || b.airborne() || b.height > 0. || blow.reaction > 20 {
            let up = if b.height > 0. {
                0.07
            } else if hard {
                0.12
            } else {
                0.095
            };
            b.launch(up, knock * 0.028, hard);
        } else if blow.reaction >= 12 {
            b.start(Down, m::TRIP);
            b.push = knock * 0.1;
        } else {
            b.start(Hit, level + if crouched { m::STAGGER_LOW } else { m::STAGGER[usize::from(blow.part.min(2))] });
            b.push = knock * 0.16;
        }
    }

    /// Player i has player j in the hands: `throw` starts, or goes on, and j moves as its script says.
    fn seize(&mut self, all: &[Fighter], [i, j]: [usize; 2], throw: u16) {
        let t = all[self.players[i].fighter].motion(throw);
        let frame = usize::from(all[self.players[j].fighter].costumes.first().map_or(0, |c| c.frame)).min(2);
        let Some(victim) = t.victims.map(|v| v[frame]) else {
            // not a throw but the rest of a rush, with hits of its own
            let a = &mut self.players[i];
            let (class, id, action) = (a.class, a.id, a.action);
            a.start(action, throw);
            (a.class, a.id, a.rushes, a.follows) = (class, id, true, true);
            return;
        };
        let v = all[self.players[i].fighter].motion(victim);
        let a = &mut self.players[i];
        if a.motion != throw {
            let (class, id, action) = (a.class, a.id, if a.airborne() { AirAttack } else { Attack });
            a.start(action, throw);
            (a.class, a.id, a.frame, a.follows) = (class, id, t.hold.0, true);
        }
        a.holds = Some(j);
        a.connected = true;
        // no blow of the throw is given twice, and those given before now are over
        a.struck = [u32::MAX; 4];
        let (now, face, height) = (a.frame, a.face, a.height);
        let at = |p: &[i32], n: u16| p.get(usize::from(n)).or(p.last()).copied().unwrap_or(0) as f32 * 0.01;
        let from = a.pos - face * at(&t.path, now);
        // (one that may still be broken gives none yet)
        let plain = m::THROW[..2].contains(&throw);
        let early: Vec<_> = t.hits.iter().filter(|h| h.0 <= now && !plain).copied().collect();
        let last = t.hits.iter().map(|h| h.0.saturating_sub(t.hold.0) + 1).max().unwrap_or(0);
        let b = &mut self.players[j];
        let slip = b.pos - (from + face * at(&v.path, 0) + face.perp() * at(&v.side, 0));
        b.start(Held, victim);
        (b.push, b.drift, b.buffer, b.height) = (Vec2::ZERO, Vec2::ZERO, None, height);
        b.frame = now.saturating_sub(t.hold.0);
        b.held = Some(Hold { by: i, from, face, slip, until: last, last: None });
        for h in early {
            self.wound(all, [i, j], h.3, throw);
        }
    }
    /// A blow for who is held: it takes, and nothing else changes.
    fn wound(&mut self, all: &[Fighter], [i, j]: [usize; 2], blow: usize, motion: u16) {
        let Some(blow) = all[self.players[i].fighter].blows.get(blow).filter(|b| b.reaction < 255).copied() else {
            return;
        };
        self.hurt([i, j], &blow, motion, false);
        let b = &mut self.players[j];
        if let Some(h) = &mut b.held {
            h.last = Some(blow);
        }
        self.impact = Some(Impact { point: b.pos, height: b.height + 1., blocked: false, of: blow.of, age: 0 });
        self.stop(i, j, 4);
    }
    /// Those who are thrown go where the thrower's script has them.
    fn carry(&mut self, all: &[Fighter], still: &[bool]) {
        for j in 0..self.players.len() {
            let (Held, Some(mut h)) = (self.players[j].action, self.players[j].held) else { continue };
            if still[h.by] || still[j] {
                continue;
            }
            let a = &self.players[h.by];
            let f = &all[a.fighter];
            let plain = m::THROW[..2].contains(&a.motion);
            // the same buttons at once break a plain one
            let frame = self.players[j].frame;
            if a.holds == Some(j) && plain && frame < BREAK && self.players[j].pressed.0 & (HP | HK) != 0 {
                self.players[h.by].start(Blocked, m::BROKEN[0]);
                self.players[j].start(Blocked, m::BROKEN[1]);
                self.players[j].face = -h.face;
                continue;
            }
            if a.holds == Some(j) {
                let due = |b: &&(u16, u16, u32, usize)| match frame.cmp(&BREAK) {
                    Ordering::Less if plain => false,
                    Ordering::Equal if plain => b.0 <= a.frame,
                    _ => b.0 == a.frame,
                };
                let blows: Vec<_> = f.motion(a.motion).hits.iter().filter(due).map(|b| b.3).collect();
                let motion = a.motion;
                for blow in blows {
                    self.wound(all, [h.by, j], blow, motion);
                }
                h.last = self.players[j].held.and_then(|h| h.last);
            }
            let b = &mut self.players[j];
            let v = f.motion(b.motion);
            let at = |p: &[i32]| p.get(usize::from(b.frame)).or(p.last()).copied().unwrap_or(0) as f32 * 0.01;
            let up = if v.up.is_empty() { 0.9 } else { at(&v.up) };
            h.slip *= 0.75;
            b.pos = h.from + h.face * at(&v.path) + h.face.perp() * at(&v.side) + h.slip;
            b.held = Some(h);
            b.frame += 1;
            if b.frame < v.frames.max(h.until).max(1) {
                continue;
            }
            let height = b.height + up - 0.9;
            // back to looking at who threw it, or as it lies: on the back it looks away from its head
            let lies = f.costumes.first().and_then(|c| c.lies.get(&b.motion)).copied();
            b.face = -h.face;
            if lies.is_some() || up < 0.35 {
                let [back, ahead] = lies.unwrap_or([true, true]);
                b.face = if back == ahead { -h.face } else { h.face };
                b.start(Down, m::LIE[usize::from(!back)]);
                b.height = 0.;
            } else if let Some(blow) = h.last.filter(|l| l.reaction >= 12 || height > 0.3) {
                b.height = height.max(0.01);
                self.react(j, &blow, h.face * (f32::from(blow.knock) * 0.01));
            } else {
                b.start(Hit, m::STAGGER[1] + 3);
                b.height = 0.;
            }
        }
    }

    /// The sounds and effects of this frame of player i's motion.
    fn perform(&mut self, all: &[Fighter], i: usize) {
        let p = &mut self.players[i];
        if p.action == Win {
            return;
        }
        // whose motion it is: the thrower's own file has that of who is thrown
        let whose = p.held.map_or(i, |h| h.by);
        let from = if std::mem::take(&mut p.fresh) { 0 } else { p.frame };
        let p = &self.players[i];
        let f = &all[self.players[whose].fighter];
        let now = f.motion(p.motion);
        let round = if p.looped() { now.frames.max(1) } else { u16::MAX };
        let on = |t: u16| (from % round..=p.frame % round).contains(&t);
        let who = self.players[whose].fighter;
        self.cues.extend(now.sounds.iter().filter(|s| on(s.0)).map(|s| (who, s.1, f32::from(s.2) * 0.01)));
        let place = p.held.map_or((i, p.pos, p.height, p.face), |h| (i, h.from, p.height, h.face));
        let new: Vec<_> = now
            .effects
            .iter()
            .filter(|e| on(e.0))
            .map(|e| Shot::new(f, e, p.motion, p.class, (whose, place.1, place.2, place.3)))
            .collect();
        for mut s in new {
            if let Some((_, by)) = &mut s.on {
                *by = s.pos - p.pos;
            }
            self.shots.push(s);
        }
        // more than anybody can see
        let much = self.shots.len().saturating_sub(48);
        self.shots.drain(..much);
    }

    fn contact(&mut self, all: &[Fighter]) -> Event {
        let before = self.players.clone();
        let mut event = Event::None;
        for i in 0..before.len() {
            let a = &before[i];
            // two blows at once hit both, but who is in somebody's hands gives none
            let now = &self.players[i];
            if !matches!(a.action, Attack | AirAttack) || a.holds.is_some() || now.action == Held {
                continue;
            }
            let f = &all[a.fighter];
            let motion = f.motion(a.motion);
            // hands that reach for somebody
            let (throw, first, last) = match motion.goes {
                Some(Goes::Reach(t)) if t == a.motion => (Some(t), 2, 8),
                Some(Goes::Reach(t)) => (Some(t), 4, motion.frames * 3 / 4),
                _ if m::THROW.contains(&a.motion) => (Some(a.motion), motion.hold.0, motion.hold.0),
                _ => (None, 0, 0),
            };
            if let Some(throw) = throw {
                if now.motion == a.motion && (first..=last).contains(&a.frame) {
                    let reach = if m::THROW.contains(&throw) { 1.3 } else { 1. };
                    let ready = !self.spared(a.foe) && self.players[a.foe].within_reach(a.pos, a.height, reach);
                    if ready {
                        self.seize(all, [i, a.foe], throw);
                        event = Event::Hit(a.foe);
                    } else if m::THROW[..2].contains(&throw) {
                        self.players[i].start(Blocked, m::BROKEN[0]);
                    }
                }
                continue;
            }
            let on = |h: &(u16, u16, u32, usize)| (h.0..h.1.max(h.0 + 1)).contains(&a.frame);
            let legs = motion.hits.iter().filter(|h| on(h)).any(|h| h.2 & 0xfc00 != 0);
            // a hit without a limb is an effect in front of the fighter
            let wide = motion.hits.iter().filter(|h| on(h)).any(|h| h.2 == 0);
            let reach = match () {
                _ if a.rushes => 3.,
                _ if wide => {
                    if a.class >= 20 {
                        2.4
                    } else {
                        1.6
                    }
                }
                _ if legs => 1.3,
                _ => 1.1,
            };
            let behind = if a.rushes { -3. } else { -0.1 };
            for (j, b) in before.iter().enumerate() {
                // a blow meets everybody in its way
                if !self.against(i, j) || self.spared(j) {
                    continue;
                }
                let new = |(k, h): &(usize, &(u16, u16, u32, usize))| on(h) && self.players[i].struck[j] >> k & 1 == 0;
                let Some((k, hit)) = motion.hits.iter().take(32).enumerate().find(new) else { continue };
                let Some(blow) = f.blows.get(hit.3).filter(|b| b.reaction < 255) else { continue };
                let delta = b.pos - a.pos;
                let ahead = delta.dot(a.face);
                if !(behind..=reach).contains(&ahead)
                    || a.face.perp_dot(delta).abs() > 0.5
                    || (a.height - b.height).abs() > 1.3
                {
                    continue;
                }
                self.players[i].struck[j] |= 1 << k;
                self.players[i].connected = true;
                let hit = self.strike(all, [i, j], blow, a.motion, a.face, By::Limb);
                if hit == Event::None {
                    continue;
                }
                event = hit;
                if let (Some(Goes::Hit(throw)), Event::Hit(who)) = (motion.goes, &event)
                    && *who == j
                    && self.players[i].motion == a.motion
                    && self.players[j].alive()
                {
                    self.seize(all, [i, j], throw);
                }
            }
        }
        let hit = self.fly(all);
        if hit != Event::None {
            event = hit;
        }
        self.space();
        event
    }

    /// The effects go on, and give their blows.
    fn fly(&mut self, all: &[Fighter]) -> Event {
        let mut event = Event::None;
        let shots = std::mem::take(&mut self.shots);
        let meets = |s: &Shot| {
            shots
                .iter()
                .any(|o| s.flies() && o.flies() && self.against(s.owner, o.owner) && s.pos.distance(o.pos) < 0.7)
        };
        let gone: Vec<_> = shots.iter().map(meets).collect();
        for (mut s, gone) in shots.into_iter().zip(gone) {
            let owner = &self.players[s.owner];
            if let Some((motion, by)) = s.on {
                // it is over with the motion
                if owner.motion != motion {
                    continue;
                }
                s.pos = owner.pos + by;
            }
            if !s.step() || gone {
                continue;
            }
            let mut spent = false;
            for j in 0..self.players.len() {
                let p = &self.players[j];
                if !self.against(s.owner, j) || self.spared(j) || !s.reaches(p.pos, p.height) {
                    continue;
                }
                let f = &all[self.players[s.owner].fighter];
                let Some(blow) = s.blow(j).and_then(|b| f.blows.get(b)) else { continue };
                spent |= s.meet(j);
                let way = if s.speed > 0. { s.way } else { (p.pos - self.players[s.owner].pos).normalize_or(s.way) };
                let hit = self.strike(all, [s.owner, j], blow, s.motion, way, By::Shot);
                if hit != Event::None {
                    event = hit;
                }
            }
            if !spent {
                self.shots.push(s);
            }
        }
        event
    }

    fn next_round(&mut self, all: &[Fighter]) {
        let mut next = self.again(all);
        next.wins = self.wins.clone();
        next.round = self.round.saturating_add(1);
        for (new, old) in next.players.iter_mut().zip(&self.players) {
            new.power = old.power;
        }
        *self = next;
    }

    fn fade(&mut self) {
        self.impact = self.impact.filter(|h| h.age < 14).map(|h| Impact { age: h.age + 1, ..h });
    }
    pub fn tick(&mut self, all: &[Fighter], input: &Input) -> Event {
        self.cues.clear();
        let key = |k| input.keys.iter().any(|v| v.1 == k);
        if key(Key::Back) {
            return Event::Leave;
        }
        if self.mode == Mode::Demo && key(Key::Start) {
            self.mode = Mode::Solo;
            self.paused = false;
            return Event::None;
        }
        if input.blurred {
            self.paused = true;
        } else if key(Key::Start) {
            if matches!(self.phase, Phase::Result(n) if n >= 45) && self.finished() {
                return Event::Continue;
            }
            if !matches!(self.phase, Phase::Result(_)) || self.paused {
                self.paused = !self.paused;
            }
            return Event::None;
        }
        if self.paused {
            if key(Key::Button(2)) {
                *self = self.again(all);
            }
            return Event::None;
        }
        self.ticks = self.ticks.wrapping_add(1);
        self.fade();
        self.note = self.note.filter(|n| n.2 < 70).map(|(n, i, age)| (n, i, age + 1));
        for p in &mut self.players {
            // the bar waits for the end of a combo
            if p.taken.is_empty() || p.hp == 0 {
                p.shown = p.shown.saturating_sub(12).max(p.hp);
            }
        }
        let playing = match self.phase {
            Phase::Ready(n) => {
                self.phase = if n <= 1 { Phase::Play } else { Phase::Ready(n - 1) };
                for p in &mut self.players {
                    p.frame += 1;
                }
                return Event::None;
            }
            Phase::Result(n) => {
                self.phase = Phase::Result(n.saturating_add(1));
                if n >= 190 {
                    if !self.finished() {
                        self.next_round(all);
                        return Event::None;
                    } else if self.mode == Mode::Demo {
                        return Event::Leave;
                    }
                }
                if n == 50
                    && let Some(side) = self.winner()
                {
                    for i in 0..self.players.len() {
                        if self.side(i) == side && self.players[i].alive() {
                            self.players[i].start(Win, 0);
                        }
                    }
                }
                false
            }
            Phase::Play => true,
        };
        let mut pads = input.pads;
        for (i, pad) in pads.iter_mut().enumerate() {
            let computer = match self.mode {
                Mode::Demo => true,
                Mode::Party => i >= self.humans,
                Mode::Versus => false,
                Mode::Practice | Mode::Solo | Mode::Arcade => i == 1,
            };
            if !playing || self.players.get(i).is_none_or(|p| !p.alive()) || (self.mode == Mode::Practice && i == 1) {
                *pad = 0;
            } else if computer {
                *pad = self.ai(all, i);
            }
        }
        for i in 0..self.players.len() {
            self.look(i);
            let b = &self.players[self.players[i].foe];
            let p = &self.players[i];
            let near = b.within_reach(p.pos, if p.airborne() { p.height.max(0.01) } else { 0. }, 0.95);
            let p = &mut self.players[i];
            let (f, press) = (&all[p.fighter], pads[i] & !self.previous[i]);
            // short presses made while a hit holds both still are kept
            p.read(f, pads[i], press, p.right, near, self.freeze > 0 || p.hold > 0);
        }
        self.previous = pads;
        if self.freeze > 0 {
            self.freeze -= 1;
            return Event::None;
        }
        for p in &mut self.players {
            if p.free() || (p.action == Down && m::RISE.contains(&p.motion)) {
                p.taken.clear();
            }
        }
        let held: Vec<_> = self.players.iter().map(|p| p.hold > 0).collect();
        for i in 0..self.players.len() {
            if held[i] {
                self.players[i].hold -= 1;
                continue;
            }
            let at = self.players[i].pos;
            let danger = (0..self.players.len()).any(|j| {
                let b = &self.players[j];
                self.against(i, j) && b.pos.distance(at) < 2.4 && matches!(b.action, Attack | AirAttack)
            }) || self
                .shots
                .iter()
                .any(|s| !s.blows.is_empty() && self.against(i, s.owner) && s.pos.distance(at) < 1.5);
            let toward = (self.players[self.players[i].foe].pos - at).normalize_or(self.players[i].face);
            let was = (self.players[i].motion, self.players[i].class);
            let p = &mut self.players[i];
            let f = &all[p.fighter];
            p.advance(f, toward, danger);
            p.chain = p.chain.saturating_sub(1);
            if p.chain == 0 {
                p.combo = 0;
            }
            if p.class >= 20 && was.1 < 20 {
                self.freeze = 20;
            }
            self.perform(all, i);
        }
        self.carry(all, &held);
        if !playing {
            self.space();
            return Event::None;
        }
        let event = self.contact(all);
        if self.mode == Mode::Practice {
            self.quiet = self.quiet.saturating_add(1);
            if self.quiet > 120 {
                self.players[1].hp = self.players[1].life;
                self.players[1].shown = self.players[1].life;
                self.players[0].power = POWER;
            }
        } else {
            self.time = self.time.saturating_sub(1);
            let stands = |side| (0..self.players.len()).any(|i| self.side(i) == side && self.players[i].alive());
            if self.time == 0 || (0..self.wins.len()).filter(|&s| stands(s)).count() < 2 {
                self.phase = Phase::Result(0);
                if let Some(i) = self.winner() {
                    self.wins[i] += 1;
                    return Event::Finish(i);
                }
            }
        }
        event
    }
}
