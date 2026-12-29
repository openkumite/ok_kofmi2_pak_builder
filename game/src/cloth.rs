//! Hair and clothes, moved as the disc's program moves them: each bone's end keeps half of its way, falls (hair is drawn
//! back to its place instead), stays out of the body and above the floor, and turns the bone before it as far as the
//! limits let it.
use crate::moves::Costume;
use glam::{Mat4, Quat, Vec3};
use kumite_assets::console::formats::gltf_model::Node;
use serde::Deserialize;

/// Metres a tick (98/60 cm).
const FALL: f32 = 0.0163333;
const KEEP: f32 = 0.5;
/// A fighter who is suddenly this far away did not move there.
const JUMP: f32 = 0.6;

#[derive(Deserialize)]
pub struct Item {
    bone: u32,
    piece: u32,
    kind: u32,
    /// How many of the first bones only follow the body.
    still: usize,
    /// Most x, y, z, then least, for the first bone that moves and for the others: degrees, or cm for some kinds.
    limits: [[f32; 6]; 2],
}
#[derive(Deserialize)]
pub struct Ball {
    bone: u32,
    /// It also reaches to the next bone.
    long: bool,
    radius: f32,
    at: [f32; 3],
}

/// The names that the bones' numbers stand for.
fn name(bone: u32) -> Option<&'static str> {
    Some(match bone {
        1 => " Pelvis",
        2 => " Spine",
        3 => " Spine1",
        4 => " Spine2",
        5 => " Neck",
        6 => " Head",
        10 => " R Clavicle",
        11 => " R UpperArm",
        12 => " R ForeArm",
        13 => " R Hand",
        20 => " L Clavicle",
        21 => " L UpperArm",
        22 => " L ForeArm",
        23 => " L Hand",
        30 => " R Thigh",
        31 => " R Calf",
        32 => " R Foot",
        40 => " L Thigh",
        41 => " L Calf",
        42 => " L Foot",
        _ => return None,
    })
}

#[derive(Clone)]
struct Joint {
    node: usize,
    parent: usize,
    /// The parent turns to follow this one, within these limits.
    swings: bool,
    limits: [f32; 6],
    /// The bone in whose space the limits are a box; none: they are angles.
    boxed: Option<usize>,
    /// Hair: how strongly it is drawn back, and to where in the item's space.
    back: Option<(f32, usize, Vec3)>,
    pos: Vec3,
    way: Vec3,
    /// The turn of the parent.
    turn: Quat,
}

#[derive(Clone, Default)]
pub struct Cloth {
    joints: Vec<Joint>,
    balls: Vec<(usize, Option<usize>, f32, Vec3)>,
    tick: u32,
    set: bool,
}

fn local(n: &Node) -> Mat4 {
    Mat4::from_scale_rotation_translation(n.s, n.r, n.t)
}

/// `x` within the limits, whose greatest counts first when they cross.
fn within(x: f32, most: f32, least: f32) -> f32 {
    if x > most { most } else { x.max(least) }
}

impl Cloth {
    pub fn new(nodes: &[Node], costume: &Costume) -> Self {
        let mut this = Self::default();
        let find = |bone| name(bone).and_then(|end| nodes.iter().position(|n| n.name.ends_with(end)));
        for item in &costume.cloth {
            let end = format!("_{:02}{:02}", item.bone, item.piece);
            let Some(root) = nodes.iter().position(|n| n.name.ends_with(&end)) else { continue };
            // (node, depth, first of the chain that does not move); parents come before their children
            let mut found = vec![(root, 0, root)];
            let mut next = 0;
            while let Some(&(up, depth, held)) = found.get(next) {
                next += 1;
                for (i, _) in nodes.iter().enumerate().filter(|n| n.1.parent == Some(up)) {
                    let depth = depth + 1;
                    let mut at = local(&nodes[i]);
                    let mut above = up;
                    while above != root {
                        at = local(&nodes[above]) * at;
                        above = nodes[above].parent.unwrap_or(root);
                    }
                    let boxed = matches!(item.kind, 0x3 | 0x300 | 0x401).then_some(held);
                    let hair = item.kind >> 8 == 1;
                    this.joints.push(Joint {
                        node: i,
                        parent: up,
                        swings: depth > item.still.max(1),
                        limits: item.limits[usize::from(depth > item.still + 1)],
                        boxed,
                        back: hair.then(|| (1. / (depth as f32 + 7.), root, at.w_axis.truncate())),
                        pos: Vec3::ZERO,
                        way: Vec3::ZERO,
                        turn: Quat::IDENTITY,
                    });
                    found.push((i, depth, if depth <= item.still { i } else { held }));
                }
            }
        }
        for b in &costume.balls {
            let after = b.long.then(|| find(b.bone + 1)).flatten();
            this.balls.extend(find(b.bone).map(|n| (n, after, b.radius * 0.01, Vec3::from(b.at))));
        }
        this
    }

    fn outside(&self, now: &[Mat4], mut p: Vec3) -> Vec3 {
        for &(bone, after, radius, at) in &self.balls {
            let from = now[bone].transform_point3(at);
            let along = after.map_or(Vec3::ZERO, |a| now[a].w_axis.truncate() - now[bone].w_axis.truncate());
            let t = (p - from).dot(along) / along.length_squared().max(1e-6);
            let out = p - (from + along * t.clamp(0., 1.));
            if out.length() < radius {
                p += out.normalize_or_zero() * (radius - out.length());
            }
        }
        p
    }

    /// The whole fighter was moved so far.
    pub fn shift(&mut self, by: Vec3) {
        self.joints.iter_mut().for_each(|j| j.pos += by);
    }

    /// Turns the bones in `now`, the places of all nodes, after the ticks since the last picture.
    pub fn swing(&mut self, nodes: &[Node], now: &mut [Mat4], tick: u32) {
        let steps = if self.set { tick.saturating_sub(self.tick).min(4) } else { 0 };
        self.tick = tick;
        for _ in 0..steps {
            self.step(nodes, now);
        }
        // the places for the turns of the last tick, and where everything starts from the first time
        for j in &mut self.joints {
            if j.swings {
                let base = nodes[j.parent].parent.map_or(Mat4::IDENTITY, |p| now[p]) * local(&nodes[j.parent]);
                now[j.parent] = base * Mat4::from_quat(j.turn);
            }
            now[j.node] = now[j.parent] * local(&nodes[j.node]);
            let at = now[j.node].w_axis.truncate();
            if !self.set || at.distance(j.pos) > JUMP {
                (j.pos, j.way) = (at, Vec3::ZERO);
            }
        }
        self.set = true;
    }

    fn step(&mut self, nodes: &[Node], now: &mut [Mat4]) {
        for k in 0..self.joints.len() {
            let j = &self.joints[k];
            let mut turn = j.turn;
            if j.swings {
                let base = nodes[j.parent].parent.map_or(Mat4::IDENTITY, |p| now[p]) * local(&nodes[j.parent]);
                let mut to = j.pos + j.way;
                if j.back.is_none() {
                    to.y -= FALL;
                }
                to = self.outside(now, to);
                to.y = to.y.max(0.01);
                let l = j.limits;
                if let Some(held) = j.boxed {
                    let p = now[held].inverse().transform_point3(to);
                    let p = Vec3::new(within(p.x, l[0], l[3]), within(p.y, l[1], l[4]), within(p.z, l[2], l[5]));
                    to = now[held].transform_point3(p);
                }
                let d = base.inverse().transform_point3(to).normalize_or(Vec3::X);
                let mut up = d.y.clamp(-1., 1.).asin();
                let mut side = (-d.z).atan2(d.x);
                if j.boxed.is_none() {
                    up = within(up.to_degrees(), l[0], l[3]).to_radians();
                    side = within(side.to_degrees(), l[1], l[4]).to_radians();
                }
                turn = Quat::from_rotation_y(side) * Quat::from_rotation_z(up);
                now[j.parent] = base * Mat4::from_quat(turn);
            }
            let at = now[j.parent] * local(&nodes[j.node]);
            now[j.node] = at;
            let at = at.w_axis.truncate();
            let mut way = at - j.pos;
            if let Some((pull, root, place)) = j.back {
                way -= (at - now[root].transform_point3(place)) * pull;
            }
            let j = &mut self.joints[k];
            (j.turn, j.pos, j.way) = (turn, at, way * KEEP);
        }
    }
}
