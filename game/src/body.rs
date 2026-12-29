//! A fighter's model for another game's picture: the disc has a skeleton for each mesh, here all are on one, with a list of
//! triangles for each picture.
use crate::{glb::Info, moves::Costume};
use anyhow::{Context, Result, anyhow, ensure};
use glam::{Mat4, Vec3};
use kumite_assets::console::formats::gltf_model::{self as model, Clip, Node};
use std::collections::{BTreeSet, HashMap};

/// The models are in centimetres under a node that makes them metres.
pub const UNIT: f32 = 0.01;

#[derive(Clone, Copy)]
pub struct Corner {
    /// In metres, as the fighter stands without a motion.
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub joints: [u16; 4],
    pub weights: [f32; 4],
}
pub struct Part {
    pub corners: Vec<Corner>,
    pub indices: Vec<u32>,
    pub picture: usize,
    /// Its material has soft edges.
    pub soft: bool,
    /// The staff: whether this one is there while it is out of the hand, or while it is in it.
    pub loose: Option<bool>,
}
pub struct Body {
    pub nodes: Vec<Node>,
    pub clips: HashMap<String, Clip>,
    /// Without a motion.
    pub rest: Vec<Mat4>,
    /// The nodes that move something, or are a bone.
    pub joints: Vec<usize>,
    pub parts: Vec<Part>,
    pub pictures: Vec<image::RgbaImage>,
}

/// Which of the two staffs a mesh is: the disc has one in the hand and one that moves by itself.
fn staff(name: &str) -> Option<bool> {
    let name = name.trim_end_matches("Shape");
    let held = name.ends_with("bi_boR") || name.ends_with("lk_armsR");
    if name.starts_with("staff_") { Some(true) } else { held.then_some(false) }
}

impl Body {
    pub fn read(bytes: &[u8], costume: &Costume) -> Result<Self> {
        let info = Info::read(bytes)?;
        let m = model::ModelData::from_glb(bytes).map_err(|e| anyhow!("{}: {e}", costume.file))?;
        let skins = info.skins(bytes)?;
        let rest = model::rest_globals(&m.nodes);
        // by picture, soft edges and staff
        type Lists = HashMap<(usize, bool, Option<bool>), (Vec<Corner>, Vec<u32>)>;
        let mut lists = Lists::new();
        let mut used: BTreeSet<usize> = costume.bones.iter().flatten().copied().collect();
        let (mut before, mut k) = (usize::MAX, 0);
        for p in &m.prims {
            let node = p.node as usize;
            k = if node == before { k + 1 } else { 0 };
            before = node;
            let (material, skin) = info.part(node, k)?;
            let soft = info.materials.get(material).context("missing material")?["alphaMode"] == "BLEND";
            let start = p.first_index as usize;
            let ix = m.indices.get(start..start + p.count as usize).context("bad triangle list")?;
            let (lo, hi) = (*ix.iter().min().context("empty part")?, *ix.iter().max().context("empty part")?);
            let bones = skin.map(|k| skins.get(k).context("missing skeleton")).transpose()?;
            // from the mesh's own place to where the skeleton stands; the loader did that for those without one
            let place = match bones {
                Some(b) => b.first().map(|(n, inverse)| rest[*n] * *inverse).context("empty skeleton")?,
                None => Mat4::IDENTITY,
            };
            let picture = p.texture.context("a part without a picture")?;
            let (corners, indices) = lists.entry((picture, soft, staff(&m.nodes[node].name))).or_default();
            let base = corners.len() as u32;
            for v in m.vertices.get(lo as usize..=hi as usize).context("bad vertex")? {
                let mut joints = [node as u16; 4];
                if let Some(b) = bones {
                    for (j, (k, w)) in joints.iter_mut().zip(v.joints.into_iter().zip(v.weights)) {
                        // one without a weight may be anything
                        let bone =
                            if w > 0. { b.get(k as usize).context("joint outside the skeleton")? } else { &b[0] };
                        *j = bone.0 as u16;
                    }
                }
                let weights = if bones.is_some() { v.weights } else { [1., 0., 0., 0.] };
                used.extend(joints.iter().zip(weights).filter(|j| j.1 > 0.).map(|j| usize::from(*j.0)));
                corners.push(Corner {
                    pos: place.transform_point3(v.pos.into()).into(),
                    normal: place.transform_vector3(v.normal.into()).normalize_or_zero().into(),
                    uv: v.uv,
                    joints,
                    weights,
                });
            }
            indices.extend(ix.iter().map(|i| i - lo + base));
        }
        let joints: Vec<_> = used.into_iter().collect();
        let slot: HashMap<usize, u16> = joints.iter().copied().zip(0..).collect();
        let mut parts: Vec<_> = lists.into_iter().collect();
        parts.sort_by_key(|p| p.0);
        let parts = parts.into_iter().map(|((picture, soft, loose), (mut corners, indices))| {
            corners.iter_mut().for_each(|c| c.joints = c.joints.map(|j| slot.get(&j.into()).copied().unwrap_or(0)));
            Part { corners, indices, picture, soft, loose }
        });
        let picture = |i: model::Image| image::RgbaImage::from_raw(i.width, i.height, i.rgba).context("bad picture");
        let this = Self {
            parts: parts.collect(),
            pictures: m.images.into_iter().map(picture).collect::<Result<_>>()?,
            nodes: m.nodes,
            clips: m.clips,
            rest,
            joints,
        };
        ensure!(!this.parts.is_empty() && this.parts.iter().all(|p| p.picture < this.pictures.len()), "bad model");
        Ok(this)
    }
    /// The two ends of the staff in the hand.
    pub fn staff(&self) -> Option<[Vec3; 2]> {
        let on =
            || self.parts.iter().filter(|p| p.loose == Some(false)).flat_map(|p| &p.corners).map(|c| Vec3::from(c.pos));
        let far = |from: Vec3| on().max_by(|a, b| a.distance(from).total_cmp(&b.distance(from)));
        let one = far(Vec3::ZERO)?;
        Some([one, far(one)?])
    }
}
