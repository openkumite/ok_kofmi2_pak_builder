//! A fighter of this game in a match with those of others. The one they face is known here only by what a `View` says
//! of them, which the second player of the fight, a shadow on the same skeleton, stands for.
use super::*;
use crate::{
    body::{Body, Part, UNIT},
    cloth::Cloth,
    fx,
    pose::{self, LIMBS},
    sound,
};
use anyhow::{Context, Result};
use glam::{Mat4, Quat, Vec3, Vec3Swizzles};
use kumite_assets::console::formats::gltf_model::{Clip, Node};
use ok_pak_common::{
    input::Pad,
    rig::{Joint, Rig},
    versus::{Attack as Strike, Contact, Grab, Impulse, Level, Phase as Stage, Sweep, View},
};
use std::{collections::HashMap, sync::Arc};

/// Tenths of life that a match's 10000 stand for: what most fighters have.
pub const LIFE: i32 = 2000;
/// Of a fist, a foot and a staff.
const FIST: f32 = 0.2;
/// How long hands that caught somebody wait for them, in ticks.
const PATIENCE: u8 = 24;
/// How large the body is at each of [`LIMBS`], and those that others bump into.
const SIZE: [f32; 16] =
    [0.17, 0.16, 0.17, 0.13, 0.08, 0.07, 0.07, 0.08, 0.07, 0.07, 0.11, 0.09, 0.08, 0.11, 0.09, 0.08];
const SOLID: u32 = 0xfc0f;
const HEAD: usize = 3;

/// A sound of this game's and how loud it is, 1 being as it was recorded.
pub type Call = (String, f32);

struct Data {
    /// The guest alone; the shadow is the same one.
    all: [Fighter; 1],
    /// Whose sounds.
    number: usize,
    nodes: Vec<Node>,
    clips: HashMap<String, Clip>,
    /// The joints of the skin: their nodes, and from the place without a motion to them.
    skin: Vec<(usize, Mat4)>,
    hips: usize,
    limbs: [usize; 16],
    /// Over the head.
    crown: usize,
    /// The head and all that is on it.
    head: Vec<usize>,
    /// The ends of weapons by the hit's bits from 16 on, on their nodes, while they are in the hand, and of a staff that is not.
    ends: [Vec<(usize, Vec3)>; 4],
    loose: Vec<usize>,
    size: f32,
    rig: Rig,
}

#[derive(Clone)]
pub struct Guest {
    data: Arc<Data>,
    /// The guest, and the shadow of whom they face.
    fight: Fight,
    health: i32,
    floor: f32,
    cpu: bool,
    /// Ticks until a blow lets go, and until the next one is no more of the same combo.
    stun: u32,
    chain: u32,
    /// The throw that waits for one who was caught, and for how long.
    wants: Option<(u16, u8)>,
    /// Who was in the hands had so much; none: nobody is.
    pair: Option<i32>,
    /// Every node as it is shown, of the guest, and of the shadow while they throw it.
    shown: [Vec<Mat4>; 2],
    cloth: [Cloth; 2],
    /// Where the limbs were a tick ago.
    previous: Option<[Vec3; 16]>,
    /// How far the head is turned to the other, to the side and up.
    gaze: Vec2,
    calls: Vec<Call>,
}

/// Hair and clothes of a guest whom another game's motion moves, kept by whoever draws them.
pub struct Hair {
    cloth: Cloth,
    tick: u32,
    /// The fight's tick and the pose of the last picture.
    last: (u32, Vec<Mat4>),
}

/// What to draw of a fighter.
pub struct Look {
    pub parts: Vec<Part>,
    pub pictures: Vec<image::RgbaImage>,
}

/// What is out.
#[derive(Clone, Copy)]
enum Out {
    /// Which of the motion's hits.
    Limb(usize),
    /// Which shot.
    Shot(usize),
}

fn world(v: Vec2, y: f32) -> Vec3 {
    Vec3::new(v.x, y, v.y)
}
fn read(p: Pad) -> u16 {
    let ways = [(p.up, UP), (p.down, DOWN), (p.left, LEFT), (p.right, RIGHT)];
    ways.into_iter().fold(u16::from(p.buttons & 15), |all, (on, bit)| if on { all | bit } else { all })
}

/// Without a motion the fighters look along +Z, their left at +X.
fn kind(name: &str) -> Option<Joint> {
    use Joint::*;
    const NAMES: [(&str, Joint); 20] = [
        (" Pelvis", Hips),
        (" Spine", Waist),
        (" Spine2", Chest),
        (" Head", Head),
        (" R Clavicle", CollarL),
        (" R UpperArm", ArmL),
        (" R ForeArm", ElbowL),
        (" R Hand", HandL),
        (" L Clavicle", CollarR),
        (" L UpperArm", ArmR),
        (" L ForeArm", ElbowR),
        (" L Hand", HandR),
        (" R Thigh", ThighL),
        (" R Calf", KneeL),
        (" R Foot", FootL),
        (" R Toe0", ToeL),
        (" L Thigh", ThighR),
        (" L Calf", KneeR),
        (" L Foot", FootR),
        (" L Toe0", ToeR),
    ];
    NAMES.iter().find(|n| !name.starts_with("other_") && name.ends_with(n.0)).map(|n| n.1)
}

impl Data {
    /// Takes the nodes and the clips from the body. `fighter` has only the costume it wears.
    fn new(body: &mut Body, fighter: Fighter, number: usize) -> Result<Self> {
        let nodes = &body.nodes;
        let own = |end: &str| nodes.iter().position(|n| !n.name.starts_with("other_") && n.name.ends_with(end));
        let find = |end: &str| own(end).with_context(|| format!("no {end}"));
        let mut limbs = [0; 16];
        for (limb, end) in limbs.iter_mut().zip(LIMBS) {
            *limb = find(end)?;
        }
        let under = |node: usize, top: usize| std::iter::successors(Some(node), |n| nodes[*n].parent).any(|n| n == top);
        let rigid = |m: Mat4| {
            let (_, turn, at) = m.to_scale_rotation_translation();
            Mat4::from_rotation_translation(turn, at)
        };
        let slot = |node: usize| body.joints.iter().position(|j| *j == node);
        // (between two joints may be nodes that move nothing)
        let above = |j: &usize| std::iter::successors(nodes[*j].parent, |n| nodes[*n].parent).find_map(slot);
        let rig = Rig::new(
            body.joints.iter().map(|j| rigid(body.rest[*j])).collect(),
            body.joints.iter().map(above).collect(),
            body.joints.iter().map(|j| kind(&nodes[*j].name)).collect(),
            UNIT,
            None,
        );
        let mut ends: [Vec<(usize, Vec3)>; 4] = Default::default();
        if let Some(tips) = body.staff() {
            let hand = limbs[6];
            let on = tips.map(|p| (hand, body.rest[hand].inverse().transform_point3(p)));
            ends.iter_mut().for_each(|e| e.extend(on));
        } else {
            for (k, end) in ends.iter_mut().enumerate() {
                let side = if k < 2 { 'R' } else { 'L' };
                let sticks =
                    (1..4).filter_map(|n| nodes.iter().position(|x| x.name == format!("bone_stick{side}0{n}")));
                end.extend(sticks.map(|n| (n, Vec3::ZERO)));
            }
        }
        let loose = (1..6).filter_map(|n| nodes.iter().position(|x| x.name == format!("staff_bone_s{n}"))).collect();
        Ok(Self {
            number,
            skin: body.joints.iter().map(|j| (*j, body.rest[*j].inverse())).collect(),
            hips: nodes
                .iter()
                .position(|n| n.name.ends_with("_Bip01") || n.name.ends_with("_Bip"))
                .context("no hips")?,
            limbs,
            crown: own(" HeadNub").unwrap_or(limbs[HEAD]),
            head: (0..nodes.len()).filter(|n| under(*n, limbs[HEAD])).collect(),
            ends,
            loose,
            size: if fighter.costumes[0].frame == 2 { 1.2 } else { 1. },
            rig,
            all: [fighter],
            nodes: std::mem::take(&mut body.nodes),
            clips: std::mem::take(&mut body.clips),
        })
    }
    fn own(&self) -> &Fighter {
        &self.all[0]
    }
    /// The clip a player is in, and its second.
    fn moment(&self, p: &Player) -> Option<(&Clip, f32)> {
        let name = if p.action == Win { "select".into() } else { format!("motion_{:03}", p.motion) };
        let clip = self.clips.get(&name).or_else(|| self.clips.get("motion_000"))?;
        let t = f32::from(p.frame) / 60.;
        Some((clip, if p.looped() && clip.duration > 0. { t % clip.duration } else { t.min(clip.duration) }))
    }
}

impl Guest {
    /// The guest and what to draw. `fighter`: number `number` of the disc's.
    pub fn load(file: &[u8], mut fighter: Fighter, number: usize, costume: usize) -> Result<(Self, Look)> {
        let costumes = std::mem::take(&mut fighter.costumes);
        fighter.costumes = costumes.into_iter().skip(costume).take(1).collect();
        let mut body = Body::read(file, fighter.costumes.first().context("no such costume")?)?;
        fighter.prepare();
        let cloth = Cloth::new(&body.nodes, &fighter.costumes[0]);
        let data = Data::new(&mut body, fighter, number)?;
        let look = Look { parts: body.parts, pictures: body.pictures };
        let fight = Fight::new(&data.all, Mode::Versus, [0; 2]);
        let mut guest = Self {
            data: Arc::new(data),
            fight,
            health: 10000,
            floor: 0.,
            cpu: false,
            stun: 0,
            chain: 0,
            wants: None,
            pair: None,
            shown: Default::default(),
            cloth: [cloth.clone(), cloth],
            previous: None,
            gaze: Vec2::ZERO,
            calls: vec![],
        };
        guest.reset(Vec3::ZERO, Vec3::X);
        Ok((guest, look))
    }

    pub fn rig(&self) -> Rig {
        self.data.rig.clone()
    }
    pub fn inverse_bind(&self) -> impl Iterator<Item = &Mat4> {
        self.data.skin.iter().map(|s| &s.1)
    }
    fn me(&self) -> &Player {
        &self.fight.players[0]
    }
    pub fn position(&self) -> Vec3 {
        let p = self.me();
        world(p.pos, self.floor + p.height)
    }
    pub fn motion(&self) -> String {
        format!("kofmi2_{}", self.me().motion)
    }
    pub fn checksum(&self) -> u64 {
        u64::from(self.fight.hash()) << 32 | self.health as u64
    }
    pub fn set_cpu(&mut self, on: bool) {
        if on && !self.cpu {
            // two of them in one match do not think alike
            self.fight.seed = 9029 ^ (self.me().pos.x * 1000.) as i32 as u32;
        }
        self.cpu = on;
    }
    /// They stand and may do as they please.
    pub fn free(&self) -> bool {
        self.health > 0 && self.stun == 0 && self.me().free()
    }
    pub fn shift(&mut self, d: Vec3) {
        let f = &mut self.fight;
        for p in &mut f.players {
            p.pos += d.xz();
            if let Some(h) = &mut p.held {
                h.from += d.xz();
            }
        }
        f.shots.iter_mut().for_each(|s| s.pos += d.xz());
        if let Some(h) = &mut f.impact {
            h.point += d.xz();
        }
        self.shown.iter_mut().flatten().for_each(|m| m.w_axis += d.extend(0.));
        self.cloth.iter_mut().for_each(|c| c.shift(d));
        self.previous.iter_mut().flatten().for_each(|p| *p += d);
        self.floor += d.y;
    }
    pub fn set_floor(&mut self, y: f32) {
        self.shift(Vec3::Y * (y - self.floor));
    }

    pub fn pose(&mut self, at: Vec3, forward: Vec3) {
        let face = forward.xz().normalize_or(Vec2::X);
        for (i, p) in self.fight.players.iter_mut().enumerate() {
            let new = Player::new(&self.data.all, 0, at.xz() + face * 2. * i as f32);
            let old = (p.hp, p.power);
            *p = Player { life: LIFE as u16, foe: 1 - i, face: if i == 0 { face } else { -face }, ..new };
            (p.hp, p.power) = old;
        }
        self.fight.shots.clear();
        self.fight.impact = None;
        self.floor = at.y;
        (self.stun, self.chain, self.wants, self.pair, self.previous) = (0, 0, None, None, None);
        self.gaze = Vec2::ZERO;
        self.calls.clear();
        self.settle(None);
    }
    /// How long it takes, in ticks.
    pub fn win(&mut self, at: Vec3, forward: Vec3) -> u32 {
        self.pose(at, forward);
        self.fight.players[0].start(Win, 0);
        self.settle(None);
        self.data.clips.get("select").map_or(120, |c| (c.duration * 60.) as u32) + 60
    }
    pub fn reset(&mut self, at: Vec3, other: Vec3) {
        self.health = 10000;
        for p in &mut self.fight.players {
            (p.hp, p.power) = (LIFE as u16, 0);
        }
        self.fight.ticks = 0;
        self.fight.previous = [0; 4];
        (self.fight.cpu, self.fight.think) = ([0; 4], [0; 4]);
        self.pose(at, other - at);
    }

    /// Takes the picture of this tick. `foe`: the other's head.
    fn settle(&mut self, foe: Option<Vec3>) {
        let d = &self.data;
        for i in 0..if self.pair.is_some() { 2 } else { 1 } {
            let p = &self.fight.players[i];
            let mut now = pose::globals(&d.nodes, d.moment(p).into_iter());
            let hips = now[d.hips].w_axis;
            let face = p.held.map_or(p.face, |h| h.face);
            // the motions look along X, and the fight carries the fighter over the floor
            let place = Mat4::from_translation(world(p.pos, self.floor + p.height))
                * Mat4::from_rotation_y((-face.y).atan2(face.x))
                * Mat4::from_translation(Vec3::new(-hips.x, 0., -hips.z));
            now.iter_mut().for_each(|m| *m = place * *m);
            if i == 0 {
                let head = now[d.limbs[HEAD]].w_axis.truncate();
                let ahead = world(face, 0.);
                let wish = foe.filter(|_| p.free() && p.action != Run && self.stun == 0).map_or(Vec2::ZERO, |foe| {
                    let way = foe - Vec3::Y * 0.1 - head;
                    let side = -face.perp_dot(way.xz()).atan2(way.xz().dot(face));
                    Vec2::new(side.clamp(-0.7, 0.7), way.y.atan2(way.xz().length().max(0.3)).clamp(-0.45, 0.45))
                });
                self.gaze += (wish - self.gaze) * 0.15;
                let across = ahead.cross(Vec3::Y);
                let turn = Quat::from_rotation_y(self.gaze.x) * Quat::from_axis_angle(across, self.gaze.y);
                let turn = Mat4::from_translation(head) * Mat4::from_quat(turn) * Mat4::from_translation(-head);
                d.head.iter().for_each(|n| now[*n] = turn * now[*n]);
            }
            // (clothes know a floor at zero)
            let up = Mat4::from_translation(Vec3::Y * self.floor);
            let down = Mat4::from_translation(Vec3::NEG_Y * self.floor);
            now.iter_mut().for_each(|m| *m = down * *m);
            self.cloth[i].shift(Vec3::NEG_Y * self.floor);
            self.cloth[i].swing(&d.nodes, &mut now, self.fight.ticks);
            self.cloth[i].shift(Vec3::Y * self.floor);
            now.iter_mut().for_each(|m| *m = up * *m);
            self.shown[i] = now;
        }
    }
    /// Hangs hair and clothes on a `pose` that is not the guest's own, a tick on whenever it or the fight has changed. `hair`: none
    /// until then, when they go on from where they were.
    pub fn drape(&self, hair: &mut Option<Hair>, pose: &mut [Mat4]) {
        let d = &self.data;
        let hair = hair.get_or_insert_with(|| Hair {
            cloth: self.cloth[0].clone(),
            tick: self.fight.ticks,
            last: (0, vec![]),
        });
        // (while they are held the fight stands still, and who lies still does not move)
        if hair.last.0 != self.fight.ticks || hair.last.1 != pose {
            (hair.last, hair.tick) = ((self.fight.ticks, pose.to_vec()), hair.tick.wrapping_add(1));
        }
        // (what no skin is on goes along with the bone above it)
        let mut now = self.shown[0].clone();
        for (n, node) in d.nodes.iter().enumerate() {
            now[n] = match (d.skin.iter().position(|s| s.0 == n), node.parent) {
                (Some(i), _) => pose[i],
                (None, Some(p)) => now[p] * Mat4::from_scale_rotation_translation(node.s, node.r, node.t),
                _ => now[n],
            };
        }
        let floor = Vec3::Y * self.floor;
        now.iter_mut().for_each(|m| m.w_axis -= floor.extend(0.));
        hair.cloth.shift(-floor);
        hair.cloth.swing(&d.nodes, &mut now, hair.tick);
        hair.cloth.shift(floor);
        for (m, (n, _)) in pose.iter_mut().zip(&d.skin) {
            *m = Mat4::from_translation(floor) * now[*n];
        }
    }
    fn joints(&self, i: usize) -> Vec<Mat4> {
        self.data.skin.iter().map(|(n, _)| self.shown[i].get(*n).copied().unwrap_or_default()).collect()
    }
    pub fn matrices(&self) -> Vec<Mat4> {
        self.joints(0)
    }
    pub fn partner_pose(&self) -> Vec<Mat4> {
        self.joints(1)
    }
    fn head(&self, i: usize) -> Option<Vec3> {
        let at = |n: usize| Some(self.shown[i].get(n)?.w_axis.truncate());
        Some(at(self.data.limbs[HEAD])?.midpoint(at(self.data.crown)?))
    }
    fn at(&self, node: usize) -> Vec3 {
        self.shown[0][node].w_axis.truncate()
    }
    /// Where its staff is not in the hand.
    pub fn loose(&self) -> bool {
        let clip = self.data.moment(self.me()).map(|m| m.0);
        clip.is_some_and(|c| c.channels.iter().any(|c| self.data.loose.contains(&c.node)))
    }
    /// The pictures of the effects, in the match's place.
    pub fn quads(&self, cells: &fx::Cells) -> Vec<fx::Quad> {
        let mut all = fx::quads(&self.fight, cells);
        all.iter_mut().for_each(|q| q.at.y += self.floor);
        all
    }

    /// Makes no sound, for whoever does not step now.
    pub fn hush(&mut self) {
        self.calls.clear();
    }
    pub fn calls(&self) -> &[Call] {
        &self.calls
    }
    fn hear(&mut self) {
        let n = self.data.number;
        self.calls.extend(self.fight.cues.drain(..).map(|(_, id, volume)| (sound(n, id), volume * 0.6)));
    }

    /// The shadow is where the other is, and about does what the other does.
    fn mirror(&mut self, other: &View) {
        let s = &mut self.fight.players[1];
        let action = match () {
            _ if other.down => Down,
            _ if other.invulnerable => Dodge,
            _ if other.air && other.attacking => AirAttack,
            _ if other.air => Jump,
            _ if other.attacking => Attack,
            _ if other.guard => Guard,
            _ if other.crouch => Crouch,
            _ => Idle,
        };
        s.start(action, m::STANCE);
        s.height = if other.air { (other.position.y - self.floor).max(0.3) } else { 0. };
        (s.pos, s.face) = (other.position.xz(), other.forward.xz().normalize_or(Vec2::NEG_X));
        s.hp = tenths(other.health);
    }

    pub fn step(&mut self, pad: Pad, other: &View, axis: Vec3, phase: Stage) {
        self.previous = Some(self.limbs());
        self.calls.clear();
        self.pair = None;
        self.mirror(other);
        let data = Arc::clone(&self.data);
        let all = &data.all;
        let f = &mut self.fight;
        f.players[0].holds = None;
        f.line = axis.xz().normalize_or(Vec2::X);
        f.ticks = f.ticks.wrapping_add(1);
        f.fade();
        f.look(0);
        let fights = phase == Stage::Fight && self.health > 0;
        let bits = match () {
            _ if !fights => 0,
            _ if self.cpu => f.ai(all, 0),
            _ => read(pad),
        };
        let press = bits & !std::mem::replace(&mut f.previous[0], bits);
        let [p, s] = &mut f.players[..] else { return };
        let own = data.own();
        let near = s.within_reach(p.pos, if p.airborne() { p.height.max(0.01) } else { 0. }, 0.95);
        p.read(own, bits, press, p.right, near, false);
        self.chain = self.chain.saturating_sub(1);
        if self.chain == 0 {
            s.taken.clear();
        }
        if self.stun > 0 {
            // the blow of another game holds as long as that game says
            self.stun -= 1;
            p.frame = p.frame.min(own.motion(p.motion).frames.saturating_sub(2));
            if self.stun == 0 && matches!(p.action, Hit | Blocked) {
                p.start(Idle, m::STANCE);
            }
        }
        let toward = (s.pos - p.pos).normalize_or(p.face);
        let danger = other.attacking && s.pos.distance(p.pos) < 2.6;
        let was = p.motion;
        p.advance(own, toward, danger);
        if m::THROW[..2].contains(&p.motion) && p.frame > own.motion(p.motion).hold.0 {
            // nobody was there
            p.start(Blocked, m::BROKEN[0]);
        }
        let same = p.motion == was;
        self.wants = self.wants.filter(|w| same && w.1 > 0).map(|w| (w.0, w.1 - 1));
        if let Some((next, reach)) = self.hands()
            && own.motion(next).victims.is_none()
            && self.fight.players[1].within_reach(self.me().pos, self.me().height, reach)
        {
            // they reach for a rush, not for a throw
            self.go_on(next);
        }
        self.fight.perform(all, 0);
        self.drift();
        self.hear();
        self.settle(Some(other.head.unwrap_or(other.position + Vec3::Y * 1.6)));
    }
    /// The effects go on.
    fn drift(&mut self) {
        let Fight { players, shots, .. } = &mut self.fight;
        shots.retain_mut(|s| {
            if let Some((motion, by)) = s.on {
                // it is over with the motion
                if players[s.owner].motion != motion {
                    return false;
                }
                s.pos = players[s.owner].pos + by;
            }
            s.step()
        });
    }

    /// The middle of each limb.
    fn limbs(&self) -> [Vec3; 16] {
        const ENDS: [usize; 16] = [0, 1, 2, 3, 5, 6, 6, 8, 9, 9, 11, 12, 12, 14, 15, 15];
        let at = |k: usize| self.at(self.data.limbs[k]);
        let mut all: [Vec3; 16] = std::array::from_fn(|k| at(k).midpoint(at(ENDS[k])));
        all[HEAD] = self.head(0).unwrap_or(all[HEAD]);
        all
    }
    fn balls(&self) -> impl Iterator<Item = Sweep> {
        let now = self.limbs();
        let old = self.previous.unwrap_or(now);
        let size = self.data.size;
        (0..16).map(move |k| Sweep { from: old[k], to: now[k], radius: SIZE[k] * size })
    }
    /// What others bump into: without the arms, and without the legs that strike.
    pub fn body(&self) -> Vec<Sweep> {
        let p = self.me();
        let hits = &self.data.own().motion(p.motion).hits;
        let near = |h: &&(u16, u16, u32, usize)| (h.0.saturating_sub(6)..h.1 + 6).contains(&p.frame);
        let strikes = matches!(p.action, Attack | AirAttack);
        let out = hits.iter().filter(near).filter(|_| strikes).fold(0, |all, h| all | h.2);
        let solid = [0x1c00, 0xe000].iter().fold(SOLID, |s, leg| if out & leg != 0 { s & !leg } else { s });
        let on = self.balls().enumerate().filter(|(k, _)| solid >> k & 1 != 0);
        on.map(|(_, s)| Sweep { from: s.to, ..s }).collect()
    }

    /// Where a hit with these limbs is.
    fn reach(&self, limbs: u32) -> Vec<Sweep> {
        let p = self.me();
        let middle = |ahead: f32, y: f32, radius| {
            let at = world(p.pos + p.face * ahead, self.floor + p.height + y);
            Sweep { from: at, to: at, radius }
        };
        if p.rushes {
            // nothing gets out of its way
            let at = world(self.fight.players[1].pos, self.floor + self.fight.players[1].height + 1.);
            return vec![Sweep { from: at, to: at, radius: 0.4 }];
        }
        if limbs == 0 {
            // an effect in front of the fighter
            let (ahead, radius) = if p.class >= 20 { (1.3, 0.8) } else { (0.9, 0.55) };
            return vec![middle(ahead, 0.5, radius), middle(ahead, 1.3, radius)];
        }
        // the large hit farther around, and so does a super move
        let radius = FIST * self.data.size + if p.class >= 20 { 0.15 } else { 0. };
        let joint = |k: &usize| limbs >> k & 1 != 0;
        // to the far end of each
        let ends = |k: usize| [self.at(self.data.limbs[k]), self.limbs()[k]];
        let mut out: Vec<_> =
            (0..16).filter(joint).flat_map(ends).map(|at| Sweep { from: at, to: at, radius }).collect();
        let far = self.loose();
        for k in (16..20).filter(joint) {
            let held = self.data.ends[k - 16].iter().map(|(n, at)| self.shown[0][*n].transform_point3(*at));
            let ends: Vec<_> = if far { self.data.loose.iter().map(|n| self.at(*n)).collect() } else { held.collect() };
            // along it, as far apart as they are thick
            for pair in ends.windows(2) {
                let n = (pair[0].distance(pair[1]) / FIST).ceil().clamp(1., 16.) as usize;
                let along = (0..=n).map(|i| pair[0].lerp(pair[1], i as f32 / n as f32));
                out.extend(along.map(|at| Sweep { from: at, to: at, radius }));
            }
        }
        out
    }
    fn shot(&self, s: &Shot) -> Vec<Sweep> {
        let ball = |height: f32| {
            let at = world(s.pos, self.floor + height);
            Sweep { from: at - world(s.way * s.speed, s.climb), to: at, radius: s.size() }
        };
        // what stands on the floor is as tall as a man
        if s.low() { [0.3, 0.9, 1.5].map(ball).to_vec() } else { vec![ball(s.height)] }
    }
    /// The blow that is out, and where: of several the one that is nearest to the other.
    fn out(&self) -> Option<(Out, Blow, Vec<Sweep>)> {
        let (p, f) = (self.me(), self.data.own());
        let motion = f.motion(p.motion);
        let blow = |b: usize| f.blows.get(b).filter(|b| b.reaction < 255).copied();
        let hands = m::THROW.contains(&p.motion) || matches!(motion.goes, Some(Goes::Reach(_)));
        let strikes = matches!(p.action, Attack | AirAttack) && !hands && self.wants.is_none();
        let limbs = motion
            .hits
            .iter()
            .take(32)
            .enumerate()
            .filter(|_| strikes)
            .filter(|(k, h)| (h.0..h.1.max(h.0 + 1)).contains(&p.frame) && p.struck[1] >> k & 1 == 0);
        let limbs = limbs.filter_map(|(k, h)| Some((Out::Limb(k), blow(h.3)?, self.reach(h.2))));
        // (those of a throw are for who is in the hands already)
        let throws = |s: &Shot| f.motion(s.motion).victims.is_some();
        let shots = self.fight.shots.iter().enumerate().filter(|s| !throws(s.1));
        let shots = shots.filter_map(|(k, s)| Some((Out::Shot(k), blow(s.blow(1)?)?, self.shot(s))));
        let foe = self.fight.players[1].pos;
        let gap = |o: &[Sweep]| o.iter().map(|s| s.to.xz().distance(foe) - s.radius).fold(f32::MAX, f32::min);
        limbs.chain(shots).min_by(|a, b| gap(&a.2).total_cmp(&gap(&b.2)))
    }
    /// What this blow does, by this game's own reactions.
    fn strike(&self, blow: &Blow, motion: u16, limbs: u32, volumes: Vec<Sweep>) -> Strike {
        let f = self.data.own();
        let taken = &self.fight.players[1].taken;
        let nth = taken.iter().position(|m| *m == motion).unwrap_or(taken.len());
        let hurt = |k: f32| (f32::from(blow.damage) * 100000. / LIFE as f32 * SCALE[nth.min(4)] * k) as i32;
        let caught = matches!(f.motion(motion).goes, Some(Goes::Hit(_)));
        // as in [`Fight::react`]
        let (falls, flies) = (blow.reaction >= 12 && !caught, blow.reaction > 20 && !caught);
        let up = if blow.reaction >= 28 { 0.12 } else { 0.095 };
        let level = u16::from(blow.reaction / 3).min(3);
        let part = usize::from(blow.part.min(2));
        let knock = f32::from(blow.knock).abs() * 0.01;
        let slide = |speed: f32| Impulse { speed, travel: speed * 5. };
        let hit = match () {
            _ if flies => Impulse { speed: knock * 0.028, travel: knock * 0.028 * 2. * up / PULL },
            _ if falls => slide(knock * 0.1),
            _ => slide(knock * 0.16),
        };
        let frames = |m: u16| u32::from(f.motion(m).frames);
        let stun = frames(m::STAGGER[part] + level).max(if caught { 30 } else { 1 });
        Strike {
            name: format!("kofmi2_{motion}"),
            level: match (blow.guard, blow.part) {
                (1, _) | (0, 1) => Level::Mid,
                (2, _) => Level::Low,
                (_, 0) => Level::High,
                _ => Level::SpecialLow,
            },
            damage: hurt(1.),
            native_damage: i32::from(blow.damage),
            impulses: Some([hit, hit, slide(knock * 0.12)]),
            turn: None,
            limb: limbs.checked_ilog2().unwrap_or(0),
            kick: Some(limbs & 0xfc00 != 0),
            stun,
            knockdown: falls,
            counter_knockdown: falls,
            // over hips at 0.95 m
            rise: falls.then_some(if flies { up * up / (2. * PULL) / 0.95 } else { 0. }),
            counter_stun: stun,
            guard_stun: frames(m::GUARD[part.min(1)] + 3 * level + 1),
            counter_damage: hurt(COUNTER),
            unblockable: false,
            volumes,
        }
    }
    fn of(&self, out: Out) -> (u16, u32) {
        let p = self.me();
        match out {
            Out::Limb(k) => (p.motion, self.data.own().motion(p.motion).hits.get(k).map_or(0, |h| h.2)),
            Out::Shot(k) => (self.fight.shots[k].motion, 0),
        }
    }

    pub fn view(&self) -> View {
        let (p, f) = (self.me(), self.data.own());
        let strikes = matches!(p.action, Attack | AirAttack);
        let out = self.out();
        let next = f.motion(p.motion).hits.iter().filter(|h| strikes && h.0 > p.frame).min_by_key(|h| h.0);
        let next = next.and_then(|h| Some((h, f.blows.get(h.3).filter(|b| b.reaction < 255)?)));
        let stick = p.stick.now();
        let low = match p.action {
            Crouch => true,
            Guard => p.motion == m::GUARD[2],
            Blocked => (m::GUARD[2]..m::GUARD[2] + 12).contains(&p.motion),
            Attack => (m::LOW..m::LOW + 4).contains(&p.motion),
            _ => false,
        };
        let guards = p.free() || p.action == Blocked && !m::BROKEN.contains(&p.motion);
        View {
            position: self.position(),
            forward: world(p.face, 0.),
            health: self.health,
            crouch: low,
            guard: guards && (p.guard || matches!(stick, 1 | 4)),
            down: self.health == 0 || p.action == Down,
            air: p.airborne() && p.height > 0.,
            attacking: strikes && self.wants.is_none(),
            invulnerable: p.action == Win || p.action != Down && p.untouchable(),
            head: self.head(0),
            hurt: self.balls().collect(),
            attack: out.map(|(o, blow, volumes)| {
                let (motion, limbs) = self.of(o);
                self.strike(&blow, motion, limbs, volumes)
            }),
            windup: next.map(|(h, b)| (self.strike(b, p.motion, h.2, vec![]), u32::from(h.0 - p.frame))),
        }
    }

    pub fn connected(&mut self, h: &Contact) {
        let Some((out, blow, _)) = self.out() else { return };
        let (motion, _) = self.of(out);
        let data = Arc::clone(&self.data);
        let f = &mut self.fight;
        f.impact = Some(Impact {
            point: h.point.xz(),
            height: h.point.y - self.floor,
            blocked: h.blocked,
            of: blow.of,
            age: 0,
        });
        match out {
            Out::Limb(k) => {
                f.players[0].struck[1] |= 1 << k;
                f.players[0].connected = true;
            }
            Out::Shot(k) => {
                if f.shots[k].meet(1) {
                    f.shots.remove(k);
                }
            }
        }
        if h.blocked {
            f.cues.push((0, GUARDED[usize::from(blow.damage >= 10)], 1.));
            f.players[0].power = (f.players[0].power + 3).min(POWER);
        } else {
            f.hurt([0, 1], &blow, motion, h.counter);
            self.chain = h.attack.stun + 12;
            if let (Out::Limb(_), Some(Goes::Hit(next))) = (out, data.own().motion(motion).goes) {
                self.go_on(next);
            }
        }
        self.hear();
    }
    /// With a throw, which waits until the match lets it take hold, or with the rest of a rush.
    fn go_on(&mut self, next: u16) {
        let data = Arc::clone(&self.data);
        if data.own().motion(next).victims.is_some() {
            self.wants = Some((next, PATIENCE));
        } else {
            self.fight.seize(&data.all, [0, 1], next);
        }
    }

    pub fn hit(&mut self, h: &Contact, source: &View) {
        let data = Arc::clone(&self.data);
        let own = data.own();
        let p = &mut self.fight.players[0];
        let way = (p.pos - source.position.xz()).normalize_or(-p.face);
        let now = own.motion(p.motion);
        if let (Attack, Some(Goes::Counter(next))) = (p.action, now.goes)
            && (2..=now.frames * 2 / 3).contains(&p.frame)
            && p.pos.distance(source.position.xz()) < 1.8
            && self.wants.is_none()
        {
            // who waits for a blow takes the hand that gives it
            self.go_on(next);
            return;
        }
        if !h.blocked {
            self.health = (self.health - h.attack.damage).max(0);
            p.power = (p.power + (h.attack.damage.max(0) / 100) as u16).min(POWER);
        }
        p.hp = tenths(self.health);
        if p.action == Down && self.health > 0 {
            return;
        }
        self.wants = None;
        p.buffer = None;
        let part = match h.attack.level {
            Level::High => 0,
            Level::Low | Level::SpecialLow | Level::Ground => 2,
            Level::Mid => 1,
        };
        let which = if h.blocked { 2 } else { usize::from(h.counter) };
        let travel = h.attack.impulses.map_or(0.25, |i| i[which].travel).clamp(0., 2.5);
        let stun = if h.blocked { h.attack.guard_stun } else { h.attack.stun };
        let level = [18, 26, 36].iter().filter(|t| stun >= **t).count() as u16;
        let falls = h.attack.knockdown || h.counter && h.attack.counter_knockdown;
        let crouched = p.action == Crouch;
        if h.blocked {
            let low = p.stick.now() <= 3;
            p.start(Blocked, m::GUARD[if low { 2 } else { part.min(1) }] + 3 * level + 1);
        } else if falls || self.health == 0 || p.airborne() || p.height > 0. {
            let rise =
                h.attack.rise.filter(|_| p.height <= 0.).map_or(0.095, |r| (2. * PULL * r * 0.95).max(0.).sqrt());
            let up = rise.clamp(0.06, 0.15);
            p.launch(up, way * (travel * PULL / (2. * up)).min(0.07), up > 0.11);
        } else if crouched {
            p.start(Hit, m::STAGGER_LOW + level);
        } else {
            p.start(Hit, m::STAGGER[part] + level);
        }
        if p.action != Launched {
            // it slides five times as far as in its first tick
            p.push = way * travel * 0.2;
            self.stun = stun.clamp(3, 75);
        } else {
            self.stun = 0;
        }
    }

    /// Goes on by themselves, after another game had them.
    pub fn release(&mut self, v: &View) {
        self.health = v.health;
        self.pose(v.position, v.forward);
        let p = &mut self.fight.players[0];
        p.hp = tenths(v.health);
        if v.health <= 0 || v.down {
            p.start(Down, m::LIE[0]);
            self.settle(None);
        }
    }

    /// The throw that may take hold now, and from how far.
    fn hands(&self) -> Option<(u16, f32)> {
        let p = self.me();
        if let Some((next, _)) = self.wants {
            return Some((next, 2.2));
        }
        let motion = self.data.own().motion(p.motion);
        let (throw, first, last) = match motion.goes {
            Some(Goes::Reach(t)) if t == p.motion => (t, 2, 8),
            Some(Goes::Reach(t)) => (t, 4, motion.frames * 3 / 4),
            _ if m::THROW.contains(&p.motion) => (p.motion, motion.hold.0, motion.hold.0),
            _ => return None,
        };
        let due = matches!(p.action, Attack | AirAttack) && (first..=last).contains(&p.frame);
        // (a little more than among themselves: here bodies keep each other farther off)
        due.then_some((throw, if m::THROW.contains(&throw) { 1.6 } else { 1.2 }))
    }
    pub fn grab(&self, other: &View) -> Option<Grab> {
        let p = self.me();
        let (throw, reach) = self.hands()?;
        self.data.own().motion(throw).victims?;
        let near = p.pos.distance(other.position.xz()) < reach;
        let at = other.hurt.first()?.to;
        near.then(|| Grab {
            name: format!("kofmi2_{throw}"),
            // who was hit first is caught in any stance
            low: self.wants.is_some() && other.crouch,
            volumes: vec![Sweep { from: at, to: at, radius: 0.3 }],
        })
    }
    pub fn begin_grab(&mut self, other: &View) {
        let Some((throw, _)) = self.hands() else { return };
        self.calls.clear();
        self.mirror(other);
        self.wants = None;
        self.pair = Some(other.health);
        let data = Arc::clone(&self.data);
        let f = &mut self.fight;
        // what this throw takes is counted from here
        f.players[1].hp = LIFE as u16;
        f.seize(&data.all, [0, 1], throw);
        self.hear();
        self.settle(None);
    }
    /// `escape`: the other presses what breaks a throw. True when it is over: the other lies, or got away.
    pub fn step_grab(&mut self, escape: bool) -> bool {
        self.calls.clear();
        let data = Arc::clone(&self.data);
        let (all, own) = (&data.all, data.own());
        let f = &mut self.fight;
        f.ticks = f.ticks.wrapping_add(1);
        f.fade();
        f.players[1].pressed = if escape { (HP, 1) } else { (0, 0) };
        f.players[0].read(own, 0, 0, true, false, false);
        for i in 0..2 {
            let toward = f.players[i].face;
            f.players[i].advance(own, toward, false);
            f.perform(all, i);
        }
        f.carry(all, &[false; 2]);
        let s = &f.players[1];
        let over = match s.action {
            Held | Launched => false,
            Down => m::LIE.contains(&s.motion),
            _ => true,
        };
        self.drift();
        self.hear();
        self.settle(None);
        over
    }
    pub fn victim(&self) -> View {
        let p = &self.fight.players[1];
        let taken = (LIFE - i32::from(p.hp)) * 10000 / LIFE;
        View {
            health: self.pair.map_or(0, |had| (had - taken).max(0)),
            position: world(p.pos, self.floor + p.height),
            forward: world(p.face, 0.),
            down: p.action == Down,
            head: self.head(1),
            ..View::default()
        }
    }
}

/// Life in this game's tenths of what is left of 10000.
fn tenths(health: i32) -> u16 {
    ((health.max(0) * LIFE + 9999) / 10000) as u16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Catalog;
    use ok_pak_common::versus::{body_overlap, contacts};

    fn step(g: &mut [Guest; 2], pads: [Pad; 2]) {
        let seen = [g[0].view(), g[1].view()];
        for i in 0..2 {
            g[i].step(pads[i], &seen[1 - i], Vec3::X, Stage::Fight);
        }
        let seen = [g[0].view(), g[1].view()];
        for h in contacts([&seen[0], &seen[1]]) {
            g[h.attacker].connected(&h);
            g[1 - h.attacker].hit(&h, &seen[h.attacker]);
        }
        let by = Vec3::X * body_overlap(&g[0].body(), &g[1].body(), Vec3::X) / 2.;
        g[0].shift(-by);
        g[1].shift(by);
    }
    fn place(g: &mut [Guest; 2], apart: f32) {
        let at = [Vec3::X * -apart / 2., Vec3::X * apart / 2.];
        (0..2).for_each(|i| g[i].reset(at[i], at[1 - i]));
    }
    fn pad(buttons: u8) -> Pad {
        Pad { buttons, ..Pad::default() }
    }

    /// `KOFMI2_ASSETS`: the converted data. Everybody stands, strikes, throws, falls and wins.
    #[test]
    fn everybody_fights_as_a_guest() {
        let Some(root) = std::env::var_os("KOFMI2_ASSETS") else { return };
        let root = &std::path::PathBuf::from(root);
        let manifest = &std::fs::read(root.join("manifest.json")).unwrap();
        std::thread::scope(|scope| {
            for part in 0..6 {
                scope.spawn(move || {
                    for costume in 0..2 {
                        let fighters = Catalog::parse(manifest).unwrap().fighters;
                        for (n, f) in fighters.into_iter().enumerate().skip(part).step_by(6) {
                            let file = std::fs::read(root.join("assets").join(&f.costumes[costume].file)).unwrap();
                            fights(&file, f, n, costume);
                        }
                    }
                });
            }
        });
    }
    /// Until one of the first `ticks` in which they grab.
    fn grabs(g: &mut [Guest; 2], pads: impl Fn(u32) -> Pad, ticks: u32) -> bool {
        (0..ticks).any(|t| {
            step(g, [pads(t), pad(0)]);
            let other = g[1].view();
            g[0].grab(&other).is_some_and(|grab| grab.touches(&other))
        })
    }
    /// Lets the throw go on to its end; how it left the other.
    fn throws(g: &mut [Guest; 2], escape: bool, who: &str) -> View {
        let other = g[1].view();
        g[0].begin_grab(&other);
        let long = (0..900).find(|_| {
            let over = g[0].step_grab(escape);
            assert!(g[0].partner_pose().iter().chain(&g[0].matrices()).all(|m| m.is_finite()), "{who}");
            over
        });
        assert!(long.is_some(), "{who}: a throw without an end");
        let v = g[0].victim();
        g[1].release(&v);
        v
    }
    fn fights(file: &[u8], f: Fighter, n: usize, costume: usize) {
        let who = &format!("{} {costume}", f.name);
        let (me, look) = Guest::load(file, f, n, costume).unwrap();
        assert!(me.data.skin.len() <= 160 && !look.parts.is_empty(), "{who}: {} joints", me.data.skin.len());
        let rig = me.rig();
        let bone = |j| rig.bind[rig.slot(j).unwrap()].w_axis.truncate();
        assert!(bone(Joint::HandL).x < -0.3 && bone(Joint::HandR).x > 0.3, "{who}: hands");
        assert!(bone(Joint::ToeL).z > bone(Joint::FootL).z, "{who}: looks backwards");
        let mut g = [me.clone(), me];
        // they stand on the floor and look at each other
        place(&mut g, 2.4);
        (0..40).for_each(|_| step(&mut g, [pad(0); 2]));
        let feet = [Joint::FootL, Joint::FootR].map(|j| g[0].matrices()[rig.slot(j).unwrap()].w_axis.y);
        assert!(feet.iter().all(|y| (0. ..0.45).contains(y)), "{who}: feet at {feet:?}");
        assert!(g[0].view().forward.x > 0.99 && g[1].view().forward.x < -0.99);
        // in a pose of another game, bent forward, what hangs from them falls
        let lean = Mat4::from_translation(Vec3::Y) * Mat4::from_rotation_z(-1.3) * Mat4::from_translation(Vec3::NEG_Y);
        let stiff: Vec<Mat4> = g[0].matrices().iter().map(|m| lean * *m).collect();
        let (mut hair, mut hung) = (None, vec![]);
        for t in 0..120 {
            // (nobody is quite still)
            hung = stiff.iter().map(|m| Mat4::from_translation(Vec3::X * 1e-4 * (t % 2) as f32) * *m).collect();
            g[0].drape(&mut hair, &mut hung);
        }
        let fell: Vec<f32> = hung.iter().zip(&stiff).map(|(a, b)| a.w_axis.y - b.w_axis.y).collect();
        assert!(hung.iter().all(|m| m.is_finite() && m.w_axis.y > -0.1), "{who}: torn");
        // (some of it the body holds up)
        assert!(fell.iter().all(|y| *y < 0.25), "{who}: it rises: {fell:?}");
        assert!(who != "Terry Bogard 0" || fell.iter().any(|y| *y < -0.05), "{who}: stiff: {fell:?}");
        // each button hits from near, and does not when it is guarded
        let mut landed = [0; 2];
        for (guard, landed) in landed.iter_mut().enumerate() {
            for button in 0..4 {
                place(&mut g, 0.85);
                let away = Pad { right: guard == 1, ..pad(0) };
                step(&mut g, [pad(1 << button), away]);
                (0..70).for_each(|_| step(&mut g, [pad(0), away]));
                *landed += usize::from(g[1].health < 10000);
            }
        }
        // (standing, no low one is guarded)
        let data = Arc::clone(&g[0].data);
        let low = |k: u16| data.own().motion(m::STAND + k).hits.iter().any(|h| data.own().blows[h.3].guard == 2);
        assert!(landed[0] >= 3 && landed[1] <= (0..4).filter(|k| low(*k)).count(), "{who}: {landed:?} of 4 hit");
        // a throw ends on the floor, or is broken
        let held = |t: u32| if t < 2 { Pad { right: true, ..pad(2) } } else { pad(0) };
        let left = [false, true].map(|escape| {
            place(&mut g, 0.8);
            assert!(grabs(&mut g, held, 90), "{who} grabs nobody, {} {:?}", g[0].motion(), g[0].me().action);
            throws(&mut g, escape, who)
        });
        assert!(left[0].health < 9900 && left[1].health == 10000 && !left[1].down, "{who}: {left:?}");
        // every special move that hurts in the disc's own rules
        let mut idle = vec![];
        for c in data.own().commands.iter().filter(|c| c.after == 255 && c.class > 7) {
            let does = [0.85, 1.6].iter().any(|gap| {
                place(&mut g, *gap);
                step(&mut g, [pad(0); 2]);
                g[0].fight.players[0].begin(c.motion, c.class, false);
                (0..400).any(|_| {
                    step(&mut g, [pad(0); 2]);
                    let other = g[1].view();
                    if g[0].grab(&other).is_some_and(|grab| grab.touches(&other)) {
                        throws(&mut g, false, who);
                    }
                    g[1].health < 10000
                })
            });
            if !does && !idle.contains(&c.motion) {
                idle.push(c.motion);
            }
        }
        println!("{who}: {} joints, {landed:?}, thrown {}, idle {idle:?}", data.skin.len(), left[0].health);
        // (some only change the stance, wait for a blow, or are for one in the air or far away)
        assert!(idle.len() <= 6, "{who}: {idle:?} do nothing");
        assert!(g[0].win(Vec3::ZERO, Vec3::Z) > 60);
        (0..30).for_each(|_| step(&mut g, [pad(0); 2]));
        assert!(g[0].matrices().iter().all(|m| m.is_finite()));
    }
}
