//! Local 60 Hz matches. Both players are resolved against the same positions, so attacks can trade.
//!
//! The disc says what a command starts, when and for how much it hits, how it is guarded, how far it carries, and how long
//! staggers last (their motions' lengths), each fighter's life, speed and jumps, what a super costs and how a combo's
//! damage falls. Estimated here: reach, projectiles, what a guarded hit gives, and which moves may interrupt which.
use crate::moves::{Fighter, HK, HP, History, LK, LP, Motion, shared as m};
use glam::Vec2;
use kumite_sdk::{Input, Key, button::*};

pub const CLOCK: u16 = 60 * 60;
pub const POWER: u16 = 300;
pub const STOCK: u16 = 100;
const READY: u16 = 90;
pub const RADIUS: f32 = 5.2;
/// How far apart the players can be.
const FAR: f32 = 10.;
const APART: f32 = 0.62;
/// A combo's first, second.. different move does this much of its damage.
const SCALE: [f32; 5] = [1., 0.85, 0.7, 0.55, 0.4];
const COUNTER: f32 = 1.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Arcade,
    Solo,
    Versus,
    Practice,
    Demo,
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
    Win,
}
use Action::*;

/// A move to start as soon as it can.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Choice {
    motion: u16,
    class: u8,
    id: Option<u8>,
    cost: u16,
    follows: bool,
    buttons: u16,
    grab: bool,
}

#[derive(Clone)]
pub struct Player {
    pub fighter: usize,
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
    /// The moves of the combo.
    used: Vec<u16>,
    /// The jump: over which way, from a run.
    leap: (f32, bool),
    pull: f32,
    rise: f32,
    drift: Vec2,
    push: Vec2,
    class: u8,
    id: Option<u8>,
    grab: bool,
    struck: u32,
    connected: bool,
    juggled: u8,
    stick: History,
    /// Buttons pressed lately, to take two for one press.
    pressed: (u16, u8),
    buffer: Option<(Choice, u8)>,
    guard: bool,
}

impl Player {
    fn new(all: &[Fighter], fighter: usize, x: f32) -> Self {
        let life = all[fighter].body.life * 10;
        Self {
            fighter,
            pos: Vec2::new(x, 0.),
            height: 0.,
            face: Vec2::new(-x.signum(), 0.),
            hp: life,
            life,
            shown: life,
            power: 0,
            action: Idle,
            motion: m::STANCE,
            frame: 0,
            combo: 0,
            chain: 0,
            used: vec![],
            leap: (0., false),
            pull: 0.,
            rise: 0.,
            drift: Vec2::ZERO,
            push: Vec2::ZERO,
            class: 0,
            id: None,
            grab: false,
            struck: 0,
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
        self.struck = 0;
        self.connected = false;
        self.grab = false;
        self.id = None;
        self.class = 0;
    }
    fn free(&self) -> bool {
        matches!(self.action, Idle | Walk | Run | Crouch | Guard)
    }
    fn airborne(&self) -> bool {
        matches!(self.action, Jump | AirAttack | Launched)
    }
    /// Whether the motion goes round until something else starts.
    pub fn looped(&self) -> bool {
        matches!(self.action, Idle | Walk | Run | Crouch | Guard) || m::LIE.contains(&self.motion)
    }
    fn untouchable(&self) -> bool {
        self.action == Down
            || (self.action == Launched && self.juggled > 3)
            || (self.action == Dodge && self.frame < 22)
    }
    fn launch(&mut self, up: f32, push: Vec2, hard: bool) {
        self.start(Launched, m::FALL[usize::from(hard)]);
        self.rise = up;
        self.pull = 0.0083;
        self.drift = push;
        self.push = Vec2::ZERO;
        self.juggled += 1;
    }

    fn choose(&self, f: &Fighter, near: bool) -> Option<Choice> {
        let (buttons, way) = (self.pressed.0, self.stick.now());
        let plain = |motion| Choice { motion, class: 0, id: None, cost: 0, follows: false, buttons, grab: false };
        let first = [LP, HP, LK, HK].iter().position(|b| buttons & b != 0)? as u16;
        let blow = buttons & (HP | HK) == HP | HK;
        if self.airborne() {
            return Some(plain(if blow { m::BLOW[1] } else { m::AIR + first }));
        }
        let command = f.find(&self.stick, buttons, self.id, self.power / STOCK);
        let throws = near && matches!(way, 4 | 6) && buttons & (HP | HK) != 0;
        if let Some(c) = command.filter(|c| !throws || c.steps.len() > 1) {
            let grab = c.grabs(f.motion(c.motion));
            return Some(Choice {
                motion: c.motion,
                class: c.class.max(1),
                id: Some(c.id),
                cost: c.cost,
                follows: c.after != 255,
                buttons,
                grab,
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
            Choice { grab: true, ..plain(m::THROW[usize::from(buttons & HK != 0)]) }
        } else {
            plain(first + if way <= 3 { m::LOW } else { m::STAND })
        })
    }

    /// Takes what is pressed into the buffer; also while a hit holds both still.
    fn read(&mut self, f: &Fighter, pad: u16, press: u16, forward: f32, near: bool, frozen: bool) {
        let held = |b| i8::from(pad & b != 0);
        let x = (held(RIGHT) - held(LEFT)) * if forward < 0. { -1 } else { 1 };
        self.stick.push((5 + x + 3 * (held(UP) - held(DOWN))) as u8);
        self.guard = pad & (TARGET | SHOULDERS[3]) != 0;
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
            (self.class, self.id, self.grab) = (c.class, c.id, c.grab);
            if c.class > 7 {
                self.stick.clear();
            }
            self.power = self.power.saturating_sub(c.cost * STOCK);
        }
        let now = f.motion(self.motion);
        let over = self.frame >= now.frames.max(1);
        if matches!(self.action, Attack | Dodge) && !over {
            let at =
                |i: u16| now.path.get(i as usize).copied().unwrap_or_else(|| now.path.last().copied().unwrap_or(0));
            let rest = f.motion(m::STANCE).path.first().copied().unwrap_or(0);
            let step = at(self.frame) - if self.frame <= 1 { rest } else { at(self.frame - 1) };
            self.pos += self.face * (step as f32 * 0.01);
            if let Some(k) = m::SIDESTEP.iter().position(|&s| s == self.motion) {
                self.pos += self.face.perp() * [-0.032, 0.032][k];
            }
        }
        match self.action {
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
            Win => {}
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

/// A projectile.
#[derive(Clone, Copy)]
pub struct Shot {
    pub owner: usize,
    pub pos: Vec2,
    pub way: Vec2,
    pub age: u16,
    pub big: bool,
    motion: u16,
}
impl Shot {
    pub fn size(&self) -> f32 {
        if self.big { 0.75 } else { 0.4 }
    }
}
#[derive(Clone, Copy)]
pub struct Impact {
    pub point: Vec2,
    pub height: f32,
    pub blocked: bool,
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

pub struct Fight {
    pub mode: Mode,
    pub players: [Player; 2],
    /// From the left of the picture to the right; it turns as the players go round each other.
    pub line: Vec2,
    pub shots: Vec<Shot>,
    pub wins: [u8; 2],
    pub phase: Phase,
    pub time: u16,
    pub paused: bool,
    pub impact: Option<Impact>,
    /// What to tell about whose last hit, and since when.
    pub note: Option<(Note, usize, u8)>,
    first: bool,
    pub round: u16,
    pub ticks: u32,
    /// Sounds to play now: whose (none: the common ones) and which.
    pub cues: Vec<(Option<usize>, u16)>,
    previous: [u16; 2],
    freeze: u8,
    quiet: u16,
    seed: u32,
    cpu: [u16; 2],
    think: [u8; 2],
}

#[derive(PartialEq, Eq, Debug)]
pub enum Event {
    None,
    Hit(usize),
    Finish(usize),
    Continue,
    Leave,
}

/// Of the common sounds, those no motion's script plays: taken for guards and hits by their length and strength.
const GUARDED: u16 = 7;
const STRUCK: [u16; 3] = [13, 14, 15];

impl Fight {
    pub fn new(all: &[Fighter], mode: Mode, ids: [usize; 2]) -> Self {
        Self {
            mode,
            players: [Player::new(all, ids[0], -1.2), Player::new(all, ids[1], 1.2)],
            line: Vec2::X,
            shots: vec![],
            phase: if mode == Mode::Practice { Phase::Play } else { Phase::Ready(READY) },
            wins: [0; 2],
            time: CLOCK,
            paused: false,
            impact: None,
            note: None,
            first: false,
            round: 1,
            ticks: 0,
            cues: vec![],
            previous: [0; 2],
            freeze: 0,
            quiet: 0,
            seed: 9029,
            cpu: [0; 2],
            think: [0; 2],
        }
    }
    pub fn winner(&self) -> Option<usize> {
        // the shares of what each had
        let [a, b] = [0, 1].map(|i| u32::from(self.players[i].hp) * u32::from(self.players[1 - i].life));
        (a != b).then_some(usize::from(a < b))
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
        let (a, b) = (&self.players[i], &self.players[1 - i]);
        let gap = a.pos.distance(b.pos);
        let right = (b.pos - a.pos).dot(self.line) > 0.;
        let (toward, away) = if right { (RIGHT, LEFT) } else { (LEFT, RIGHT) };
        let coming = self.shots.iter().any(|s| s.owner != i && s.pos.distance(a.pos) < 2.);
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
            let list: Vec<Choice> = f
                .commands
                .iter()
                .filter(|c| c.after == 255 && c.cost <= power / STOCK)
                .filter(|c| !far || f.motion(c.motion).effect.is_some())
                .map(|c| {
                    let grab = c.grabs(f.motion(c.motion));
                    Choice {
                        motion: c.motion,
                        class: c.class.max(1),
                        id: Some(c.id),
                        cost: c.cost,
                        follows: false,
                        buttons: 0,
                        grab,
                    }
                })
                .collect();
            let plain =
                |motion| Choice { motion, class: 0, id: None, cost: 0, follows: false, buttons: 0, grab: false };
            let pick = self.random(list.len().max(1) as u32 * 2) as usize;
            let normal = plain(m::STAND + self.random(8) as u16);
            let choice = list.get(pick).copied().or((!far).then_some(normal));
            self.players[i].buffer = choice.map(|c| (c, 8));
        }
        self.cpu[i]
    }

    fn space(&mut self) {
        let [a, b] = &mut self.players;
        let between = b.pos - a.pos;
        let passes = |p: &Player| p.action == Dodge && m::ROLL.contains(&p.motion);
        let over = (a.height - b.height).abs() > 1.1;
        if !over && !passes(a) && !passes(b) && a.action != Down && b.action != Down {
            let axis = between.normalize_or(self.line);
            let push = (APART - between.length()).max(0.) * 0.5;
            a.pos -= axis * push;
            b.pos += axis * push;
        }
        // neither leaves the picture
        let axis = (b.pos - a.pos).normalize_or(self.line) * (a.pos.distance(b.pos) - FAR).max(0.) * 0.5;
        a.pos += axis;
        b.pos -= axis;
        a.pos = a.pos.clamp_length_max(RADIUS);
        b.pos = b.pos.clamp_length_max(RADIUS);
        // the picture turns with the players, but not round when one passes the other
        let now = (b.pos - a.pos).normalize_or(self.line);
        let now = if now.dot(self.line) < 0. { -now } else { now };
        if between.length() > 0.4 {
            self.line = self.line.lerp(now, 0.25).normalize_or(self.line);
        }
    }

    /// One hit of `motion` on player j; the attacker looks along `way`.
    fn strike(&mut self, all: &[Fighter], j: usize, motion: u16, way: Vec2, grab: bool) -> Event {
        let i = 1 - j;
        let hit = all[self.players[i].fighter].motion(motion);
        let b = &mut self.players[j];
        let level = usize::from(hit.reaction / 3).min(3) as u16;
        let low = b.stick.now() <= 3;
        let ready = b.free() || b.action == Blocked;
        let back = matches!(b.stick.now(), 1 | 4) || b.guard;
        let right = match hit.guard {
            1 => !low,
            2 => low,
            _ => true,
        };
        let blocked = !grab && ready && back && right;
        let knock = way * (f32::from(hit.knock) * 0.01);
        let height = if b.height > 0.2 { b.height + 0.8 } else { [1.45, 1.1, 0.4][usize::from(hit.part.min(2))] };
        self.impact = Some(Impact { point: b.pos - way * 0.2, height, blocked, age: 0 });
        self.quiet = 0;
        b.buffer = None;
        if blocked {
            let base = m::GUARD[if low { 2 } else { usize::from(hit.part.min(1)) }];
            b.start(Blocked, base + 3 * level + 1);
            b.push = knock * 0.12;
            self.freeze = 4;
            self.cues.push((None, GUARDED));
            self.players[i].power = (self.players[i].power + 3).min(POWER);
            return Event::None;
        }
        // a plain throw's own number is not its whole harm
        let damage = if grab { hit.damage.max(15) } else { hit.damage };
        let counter = !grab && matches!(b.action, Attack | AirAttack);
        let a = &mut self.players[i];
        a.combo = if a.used.is_empty() { 1 } else { a.combo.saturating_add(1) };
        a.chain = 60;
        let nth = a.used.iter().position(|&u| u == motion).unwrap_or_else(|| {
            a.used.push(motion);
            a.used.len() - 1
        });
        a.power = (a.power + hit.power).min(POWER);
        let part = SCALE[nth.min(4)] * if counter { COUNTER } else { 1. };
        let tenths = ((f32::from(damage) * 10. * part) as u16).max(u16::from(damage > 0));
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
        let crouched = b.action == Crouch;
        let hard = hit.reaction >= 28;
        if b.hp == 0 || b.airborne() || hit.reaction > 20 || grab {
            let up = if b.height > 0. {
                0.07
            } else if hard {
                0.12
            } else {
                0.095
            };
            b.launch(up, knock * 0.028, hard);
        } else if hit.reaction >= 12 {
            b.start(Down, m::TRIP);
            b.push = knock * 0.1;
        } else {
            b.start(Hit, level + if crouched { m::STAGGER_LOW } else { m::STAGGER[usize::from(hit.part.min(2))] });
            b.push = knock * 0.16;
        }
        self.freeze = if damage >= 14 { 9 } else { 6 };
        self.cues.push((None, STRUCK[usize::from(damage >= 8) + usize::from(damage >= 14)]));
        Event::Hit(j)
    }

    fn contact(&mut self, all: &[Fighter]) -> Event {
        let before = self.players.clone();
        let mut event = Event::None;
        for i in 0..2 {
            let (a, b) = (&before[i], &before[1 - i]);
            if !matches!(a.action, Attack | AirAttack) {
                continue;
            }
            let f = &all[a.fighter];
            let motion = f.motion(a.motion);
            let special = a.id.is_some_and(|_| a.class >= 8);
            if special
                && motion.hits.is_empty()
                && motion.effect == Some(a.frame)
                && !self.shots.iter().any(|s| s.owner == i)
            {
                self.shots.push(Shot {
                    owner: i,
                    pos: a.pos + a.face * 0.5,
                    way: a.face,
                    age: 0,
                    big: a.class >= 20,
                    motion: a.motion,
                });
            }
            let on = |h: &(u16, u16, u32)| (h.0..h.1.max(h.0 + 1)).contains(&a.frame);
            let grabs = a.grab && motion.hits.is_empty();
            let now: u32 = motion.hits.iter().take(32).enumerate().filter(|(_, h)| on(h)).map(|(k, _)| 1 << k).sum();
            let fresh = now & !a.struck != 0 || (grabs && a.frame == 8 && a.struck == 0);
            if !fresh || b.untouchable() || b.hp == 0 {
                continue;
            }
            let legs = motion.hits.iter().filter(|h| on(h)).any(|h| h.2 & 0xfc00 != 0);
            let reach = if a.grab {
                1.1
            } else if legs {
                1.3
            } else {
                1.1
            };
            let delta = b.pos - a.pos;
            let ahead = delta.dot(a.face);
            // who is thrown must stand
            let caught = !a.grab || (b.height == 0. && !matches!(b.action, Hit | Blocked | Launched));
            if !(-0.1..=reach).contains(&ahead)
                || a.face.perp_dot(delta).abs() > 0.5
                || (a.height - b.height).abs() > 1.3
                || !caught
            {
                continue;
            }
            let hit = self.strike(all, 1 - i, a.motion, a.face, a.grab);
            if hit != Event::None {
                event = hit;
            }
            self.players[i].struck |= now | u32::from(grabs) << 31;
            self.players[i].connected = true;
        }
        let shots = std::mem::take(&mut self.shots);
        let clash = shots.len() == 2 && shots[0].pos.distance(shots[1].pos) < 0.7;
        for mut s in shots {
            s.age += 1;
            s.pos += s.way * if s.big { 0.1 } else { 0.085 };
            let b = &self.players[1 - s.owner];
            let near = s.pos.distance(b.pos) < s.size() + 0.15 && b.height < 0.9;
            if near && !b.untouchable() && b.hp > 0 {
                let hit = self.strike(all, 1 - s.owner, s.motion, s.way, false);
                if hit != Event::None {
                    event = hit;
                }
            } else if !clash && s.age < 90 {
                self.shots.push(s);
            }
        }
        self.space();
        event
    }

    fn next_round(&mut self, all: &[Fighter]) {
        let mut next = Self::new(all, self.mode, [self.players[0].fighter, self.players[1].fighter]);
        next.wins = self.wins;
        next.round = self.round.saturating_add(1);
        next.seed = self.seed;
        for i in 0..2 {
            next.players[i].power = self.players[i].power;
        }
        *self = next;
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
                *self = Self::new(all, self.mode, [self.players[0].fighter, self.players[1].fighter]);
            }
            return Event::None;
        }
        self.ticks = self.ticks.wrapping_add(1);
        if let Some(h) = &mut self.impact {
            h.age += 1;
            if h.age >= 15 {
                self.impact = None
            }
        }
        self.note = self.note.filter(|n| n.2 < 70).map(|(n, i, age)| (n, i, age + 1));
        for i in 0..2 {
            // the bar waits for the end of a combo
            let open = self.players[1 - i].used.is_empty();
            let p = &mut self.players[i];
            if open || p.hp == 0 {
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
                    && let Some(i) = self.winner()
                {
                    self.players[i].start(Win, 0);
                }
                false
            }
            Phase::Play => true,
        };
        let mut pads = [input.pads[0], input.pads[1]];
        if !playing {
            pads = [0; 2];
        } else {
            if self.mode == Mode::Demo {
                pads[0] = self.ai(all, 0);
            }
            match self.mode {
                Mode::Practice => pads[1] = 0,
                Mode::Versus => {}
                _ => pads[1] = self.ai(all, 1),
            }
        }
        let between = self.players[1].pos - self.players[0].pos;
        let toward = between.normalize_or(self.line);
        let ways = [toward, -toward];
        let near = between.length() < 0.95;
        for (i, pad) in pads.into_iter().enumerate() {
            let press = pad & !self.previous[i];
            let grounded = self.players[1 - i].height == 0.;
            let f = &all[self.players[i].fighter];
            // short presses made while a hit holds both still are kept
            self.players[i].read(f, pad, press, ways[i].dot(self.line), near && grounded, self.freeze > 0);
        }
        self.previous = pads;
        if self.freeze > 0 {
            self.freeze -= 1;
            return Event::None;
        }
        for i in 0..2 {
            let b = &self.players[1 - i];
            let danger = (between.length() < 2.4 && matches!(b.action, Attack | AirAttack))
                || self.shots.iter().any(|s| s.owner != i && s.pos.distance(self.players[i].pos) < 1.5);
            let over = b.free() || (b.action == Down && m::RISE.contains(&b.motion));
            let was = (self.players[i].motion, self.players[i].class);
            let p = &mut self.players[i];
            let f = &all[p.fighter];
            p.advance(f, ways[i], danger);
            p.chain = p.chain.saturating_sub(1);
            if p.chain == 0 {
                p.combo = 0;
            }
            if over {
                p.used.clear();
            }
            if p.class >= 20 && was.1 < 20 {
                self.freeze = 20;
            }
            if !p.looped() && p.action != Win {
                let who = p.fighter;
                let sounds = f.motion(p.motion).sounds.iter().filter(|s| s.0 == p.frame && s.1 < 0x200);
                self.cues.extend(sounds.map(|s| if s.1 < 0x100 { (Some(who), s.1) } else { (None, s.1 - 0x100) }));
            }
        }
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
            if self.time == 0 || self.players.iter().any(|p| p.hp == 0) {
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
