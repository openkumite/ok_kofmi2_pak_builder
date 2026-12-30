//! One arena and up to four fighters, resident only while used. Fighters are skinned here, four bones a vertex; each of
//! their meshes has a skeleton of its own.
use crate::{
    Catalog, Page, Session,
    cloth::Cloth,
    fight::{Action, Fight, Player},
    fx,
    glb::Info,
    moves::Costume,
    pose,
    ui::Art,
};
use anyhow::{Context, Result, anyhow, ensure};
use glam::{Mat4, Vec2, Vec3, Vec3Swizzles};
use kumite_assets::console::formats::gltf_model::{self as model, Clip, ModelData};
use kumite_sdk::{
    self as sdk,
    scene::{self, Filter, Light, Scene, Shadow, Surface, Vertex},
};

const PER_SLOT: u32 = 4096;
/// The soft spot that hits and projectiles are drawn with.
const GLOW: u32 = 5 * PER_SLOT;

fn read(file: &str) -> Result<Vec<u8>> {
    sdk::file(&format!("assets/{file}")).with_context(|| format!("Missing {file}"))
}

/// The wall behind the fighters to choose from.
const WALL: u32 = GLOW + 1;
/// The effects' pictures, and for each two meshes: what covers and what glows.
const FX: u32 = GLOW + 16;

pub fn pictures(data: &Catalog) -> Result<Art> {
    let mut art = Art::new();
    for (id, p) in (1..).zip(&data.pictures) {
        let img = image::load_from_memory_with_format(&read(&p.file)?, image::ImageFormat::Png)?.into_rgba8();
        let size = [img.width(), img.height()];
        ensure!(sdk::texture(id, size, true, &img), "Cannot load {}", p.file);
        if p.name == "back001" {
            ensure!(scene::material(WALL, size, Filter::Smooth, &img), "Cannot load {}", p.file);
        }
        art.insert(p.name.clone(), (id, size.map(|x| x as f32)));
    }
    let corner = |x: f32, y: f32| Vertex {
        pos: [x * 12., 1. + y * 6., -6.],
        normal: [0., 0., 1., 0.],
        uv: [x * 4., -y * 2.],
        color: [0.35, 0.4, 0.55, 1.],
        material: [0.; 4],
    };
    let wall = [corner(-1., -1.), corner(1., -1.), corner(1., 1.), corner(-1., 1.)];
    ensure!(scene::mesh(WALL, WALL, Surface::Scenery, false, &wall, &[0, 1, 2, 0, 2, 3]), "Cannot load the wall");
    for (k, name) in (0..).zip(fx::pictures()) {
        let file = format!("kofmi2/vfx/{name}.png");
        let img = image::load_from_memory_with_format(&read(&file)?, image::ImageFormat::Png)?.into_rgba8();
        ensure!(scene::material(FX + k, [img.width(), img.height()], Filter::Smooth, &img), "Cannot load {file}");
    }
    Ok(art)
}

/// A vertex of a mesh that moves, as the file has it. All in fours, so that they are computed at once.
struct Point {
    pos: [f32; 4],
    normal: [f32; 4],
    joints: [usize; 4],
    weights: [f32; 4],
    /// Its bones and weights are those of the one before.
    same: bool,
}
type Columns = [[f32; 4]; 4];

pub struct Part {
    id: u32,
    node: usize,
    pub surface: Surface,
    /// Which picture; none is white.
    pub picture: Option<usize>,
    /// A mesh that moves has one for each vertex it sends; one that stays has none.
    points: Vec<Point>,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    skin: Option<usize>,
    /// The middle and the reach of a mesh that moves without a skeleton.
    ball: Option<(Vec3, f32)>,
    /// Back from where the loader put a mesh without a skeleton.
    local: Mat4,
}

/// `m` times `v`, without the last column's share.
fn turn(m: &Columns, v: &[f32; 4]) -> [f32; 4] {
    std::array::from_fn(|r| m[0][r] * v[0] + m[1][r] * v[1] + m[2][r] * v[2])
}

impl Part {
    pub fn moves(&self) -> bool {
        !self.points.is_empty()
    }
    fn points(vertices: &[model::Vertex], bones: Option<usize>) -> Result<Vec<Point>> {
        let mut out: Vec<Point> = Vec::with_capacity(vertices.len());
        for v in vertices {
            let (joints, weights) = match bones {
                Some(n) => {
                    // the heaviest first, so that the rest can be left out at the first without a weight
                    let mut pairs: Vec<_> = v.joints.into_iter().zip(v.weights).collect();
                    pairs.sort_by(|a, b| b.1.total_cmp(&a.1));
                    ensure!(pairs.iter().all(|p| p.1 <= 0. || (p.0 as usize) < n), "joint outside the skeleton");
                    (std::array::from_fn(|i| pairs[i].0 as usize), std::array::from_fn(|i| pairs[i].1.max(0.)))
                }
                None => ([0; 4], [1., 0., 0., 0.]),
            };
            let same = out.last().is_some_and(|p| p.joints == joints && p.weights == weights);
            let [x, y, z] = v.pos;
            let [a, b, c] = v.normal;
            out.push(Point { pos: [x, y, z, 1.], normal: [a, b, c, 0.], joints, weights, same });
        }
        Ok(out)
    }

    fn pose(&mut self, globals: &[Mat4], palettes: &[Vec<Mat4>]) {
        let alone = [globals[self.node] * self.local];
        let bones: &[Mat4] = self.skin.map_or(&alone, |k| &palettes[k]);
        let mut m = Columns::default();
        for (out, p) in self.vertices.iter_mut().zip(&self.points) {
            if !p.same {
                m = Columns::default();
                for (&j, &w) in p.joints.iter().zip(&p.weights).take_while(|x| *x.1 > 0.) {
                    let bone = bones[j].to_cols_array_2d();
                    for (m, b) in m.iter_mut().zip(&bone) {
                        for (m, b) in m.iter_mut().zip(b) {
                            *m += b * w;
                        }
                    }
                }
            }
            let at = turn(&m, &p.pos);
            out.pos = std::array::from_fn(|r| at[r] + m[3][r]);
            let n = turn(&m, &p.normal);
            let long = n[0] * n[0] + n[1] * n[1] + n[2] * n[2];
            let k = if long > 0. { 1. / long.sqrt() } else { 0. };
            out.normal = [n[0] * k, n[1] * k, n[2] * k, 0.];
        }
    }
}

pub struct Model {
    file: String,
    data: ModelData,
    pub parts: Vec<Part>,
    pub pictures: Vec<model::Image>,
    /// Those the engine has.
    materials: Vec<u32>,
    skins: Vec<Vec<(usize, Mat4)>>,
    hips: usize,
    cloth: Cloth,
}
impl Drop for Model {
    fn drop(&mut self) {
        if self.materials.is_empty() {
            return;
        }
        for part in &self.parts {
            scene::mesh(part.id, 0, Surface::Scenery, false, &[], &[]);
        }
        for &id in &self.materials {
            scene::material(id, [0, 0], Filter::Smooth, &[]);
        }
    }
}

impl Model {
    fn load(file: &str, slot: usize, loops: &[String], worn: Option<&Costume>) -> Result<Self> {
        let mut this = Self::read(file, read(file)?, slot, loops, worn)?;
        let base = slot as u32 * PER_SLOT;
        for (id, im) in (base + 1..).zip(std::mem::take(&mut this.pictures)) {
            this.materials.push(id);
            ensure!(
                scene::material(id, [im.width, im.height], Filter::Smooth, &im.rgba),
                "Cannot load a picture of {file}"
            );
        }
        // for surfaces without a picture
        this.materials.push(base);
        ensure!(scene::material(base, [1, 1], Filter::Sharp, &[255; 4]), "Cannot load {file}");
        for p in &mut this.parts {
            let texture = p.picture.map_or(base, |t| base + 1 + t as u32);
            let indices = std::mem::take(&mut p.indices);
            let moves = p.moves();
            ensure!(scene::mesh(p.id, texture, p.surface, moves, &p.vertices, &indices), "Rejected mesh in {file}");
        }
        Ok(this)
    }
    /// An arena and what moves in it all the time (`Arena::loops`), for whoever draws it themselves.
    pub fn arena(file: &str, bytes: Vec<u8>, loops: &[String]) -> Result<Self> {
        Self::read(file, bytes, 0, loops, None)
    }
    fn read(file: &str, bytes: Vec<u8>, slot: usize, loops: &[String], worn: Option<&Costume>) -> Result<Self> {
        let info = Info::read(&bytes)?;
        let data = ModelData::from_glb(&bytes).map_err(|e| anyhow!("{file}: {e}"))?;
        let actor = slot != 0;
        let limit = PER_SLOT as usize - 1;
        ensure!(
            !data.prims.is_empty() && data.prims.len() < limit && data.images.len() < limit,
            "Invalid model {file}"
        );
        let base = slot as u32 * PER_SLOT;
        let skins = info.skins(&bytes)?;
        drop(bytes);
        let mut this = Self {
            file: file.into(),
            data,
            parts: vec![],
            pictures: vec![],
            materials: vec![],
            skins,
            hips: 0,
            cloth: Cloth::default(),
        };
        let m = &mut this.data;
        let solid: Vec<_> = m.images.iter().map(|im| im.rgba.as_chunks::<4>().0.iter().all(|c| c[3] >= 250)).collect();
        this.pictures = std::mem::take(&mut m.images);
        if actor {
            let bip = |n: &model::Node| n.name.ends_with("_Bip01") || n.name.ends_with("_Bip");
            this.hips = m.nodes.iter().position(bip).with_context(|| format!("{file} has no hips"))?;
            this.cloth = worn.map(|c| Cloth::new(&m.nodes, c)).unwrap_or_default();
        }
        let rest = model::rest_globals(&m.nodes);
        let mut animated = vec![actor; m.nodes.len()];
        for clip in m.clips.values().filter(|_| !actor) {
            for ch in &clip.channels {
                animated[ch.node] = true;
            }
        }
        let (mut before, mut k) = (usize::MAX, 0);
        for (i, p) in m.prims.iter().enumerate() {
            let node = p.node as usize;
            k = if node == before { k + 1 } else { 0 };
            before = node;
            let (material, skin) = info.part(node, k)?;
            let look = info.materials.get(material).context("missing material")?;
            let start = p.first_index as usize;
            let ix = m.indices.get(start..start + p.count as usize).context("bad triangle list")?;
            let name = m.nodes[node].name.to_lowercase();
            let factor =
                [0, 1, 2, 3].map(|c| look["pbrMetallicRoughness"]["baseColorFactor"][c].as_f64().unwrap_or(1.) as f32);
            // some floors and walls are marked as seen through, and nothing of them is: drawn as such they would cost
            // what they hide, and no shadow would fall on them
            let full = p.texture.is_none_or(|t| solid.get(t) == Some(&true))
                && ix.iter().all(|&i| m.vertices.get(i as usize).is_some_and(|v| v.color[3] * factor[3] > 0.98));
            let clear = look["alphaMode"] == "BLEND" && !full;
            let surface = match (actor, clear) {
                (true, _) => Surface::Actor,
                (_, true) if name.contains("add") || name.contains("light") => Surface::Additive,
                (_, true) => Surface::Translucent,
                _ => Surface::Scenery,
            };
            let mut up = Some(node);
            // a skeleton moves its mesh from anywhere
            let mut moves = skin.is_some();
            while let Some(k) = up {
                moves |= animated[k];
                up = m.nodes[k].parent;
            }
            let lo = *ix.iter().min().context("empty part")? as usize;
            let hi = *ix.iter().max().context("empty part")? as usize;
            let vertices: Vec<_> = m
                .vertices
                .get(lo..=hi)
                .context("bad vertex")?
                .iter()
                .map(|v| {
                    let mut color = v.color;
                    for (c, x) in color.iter_mut().enumerate() {
                        *x *= factor[c];
                        if c < 3 {
                            *x = x.max(0.).powf(1. / 2.2);
                        }
                    }
                    let material = match surface {
                        Surface::Actor => [0.06, 16., 0., 1.],
                        Surface::Scenery => [0.; 4],
                        _ => [1.; 4],
                    };
                    Vertex { pos: v.pos, normal: Vec3::from(v.normal).extend(0.).into(), uv: v.uv, color, material }
                })
                .collect();
            let indices: Vec<_> = ix.iter().map(|i| i - lo as u32).collect();
            let id = base + i as u32;
            let bones = skin.map(|k| this.skins[k].len());
            let points = if moves { Part::points(&m.vertices[lo..=hi], bones)? } else { vec![] };
            let local =
                if skin.is_none() && rest[node].determinant() != 0. { rest[node].inverse() } else { Mat4::IDENTITY };
            let places = || m.vertices[lo..=hi].iter().map(|v| Vec3::from(v.pos));
            let ball = (moves && skin.is_none()).then(|| {
                let low = places().reduce(Vec3::min).unwrap_or_default();
                let mid = (low + places().reduce(Vec3::max).unwrap_or_default()) * 0.5;
                (mid, places().map(|v| v.distance(mid)).fold(0., f32::max))
            });
            let picture = p.texture;
            this.parts.push(Part { id, node, surface, picture, points, vertices, indices, skin, ball, local });
        }
        if !actor {
            this.clear_ring(loops);
        }
        let m = &mut this.data;
        // what is solid from the ring outwards, so that little is painted twice;
        // what is seen through is drawn after it: first a shining floor's mirror image below it, then the arena,
        // then what lies on it
        this.parts.sort_by_cached_key(|p| {
            let clear = matches!(p.surface, Surface::Translucent | Surface::Additive);
            let below = p.vertices.iter().all(|v| v.pos[1] <= -0.01);
            let far = p.vertices.iter().map(|v| Vec3::from(v.pos).length()).fold(0., f32::max);
            let ring = if clear || actor { 0 } else { (far * 100.) as u32 };
            (clear, clear && !below, clear && !m.nodes[p.node].name.starts_with("world"), ring)
        });
        m.indices.clear();
        m.vertices.clear();
        m.prims.clear();
        Ok(this)
    }

    fn palettes(&self, globals: &[Mat4]) -> Vec<Vec<Mat4>> {
        self.skins.iter().map(|k| k.iter().map(|&(j, inverse)| globals[j] * inverse).collect()).collect()
    }

    /// Leaves out what stands in the ring: the game's program puts such props (broken walls and pillars, windmills) in their places,
    /// in their own files they are all at the middle.
    /// shortcut: told by place; put them where they belong when the program's places are decoded.
    fn clear_ring(&mut self, loops: &[String]) {
        // Esaka's passers-by have no places either
        let mut inside: Vec<_> = self.parts.iter().map(|p| self.data.nodes[p.node].name.contains("_st16a")).collect();
        for t in [0., 0.25, 0.5, 0.75] {
            let clips = loops.iter().filter_map(|n| self.data.clips.get(n));
            let globals = pose::globals(&self.data.nodes, clips.map(|c| (c, c.duration * t)));
            let palettes = self.palettes(&globals);
            for (p, inside) in self.parts.iter_mut().zip(&mut inside) {
                // these two are the arena itself, not props
                let name = &self.data.nodes[p.node].name;
                if *inside || name.starts_with("world") || name.starts_with("m05_") {
                    continue;
                }
                p.pose(&globals, &palettes);
                *inside = heaped(p.vertices.iter().map(|v| v.pos))
                    || p.indices.as_chunks::<3>().0.iter().any(|t| {
                        let [a, b, c] = t.map(|i| Vec3::from(p.vertices[i as usize].pos));
                        // what lies on the floor is a part of it
                        let ring = |v: Vec3| v.xz().length() < 5.5 && (0.3..3.).contains(&v.y);
                        // points at most half a metre apart, for triangles larger than the ring
                        let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
                        let n = (longest * 2.).ceil().clamp(1., 60.) as usize;
                        (0..=n).any(|i| {
                            let at = |k: usize| k as f32 / n as f32;
                            (0..=n - i).any(|j| ring(a + (b - a) * at(i) + (c - a) * at(j)))
                        })
                    });
            }
        }
        let mut inside = inside.into_iter();
        self.parts.retain(|_| inside.next() == Some(false));
    }

    fn move_parts(&mut self, globals: &[Mat4], s: &mut Scene, shown: impl Fn(&Part, &str) -> bool) -> Result<()> {
        let palettes = self.palettes(globals);
        let m = &self.data;
        for p in &mut self.parts {
            if !shown(p, &m.nodes[p.node].name) {
                continue;
            }
            if !p.points.is_empty() {
                p.pose(globals, &palettes);
                ensure!(scene::mesh_move(p.id, &p.vertices), "Cannot move a mesh of {}", self.file);
            }
            s.meshes.push(p.id);
        }
        Ok(())
    }

    /// The motion's place `frame` ticks after its start.
    fn moment(&self, name: &str, frame: u32, looped: bool) -> Result<(&Clip, f32)> {
        let clip = self.data.clips.get(name).with_context(|| format!("Missing {name} in {}", self.file))?;
        let time = frame as f32 / 60.;
        Ok((clip, if looped && clip.duration > 0. { time % clip.duration } else { time.min(clip.duration) }))
    }
    /// Stands the fighter at `pos`; the fight carries it, so the motion's own way over the floor is taken out.
    fn act(&mut self, s: &mut Scene, name: &str, frame: u32, looped: bool, pos: Vec3, face: Vec2) -> Result<()> {
        let (clip, t) = self.moment(name, frame, looped)?;
        // the staff of Billy and Lilly is either in the hand or free
        let free = clip.channels.iter().any(|c| self.data.nodes[c.node].name.starts_with("staff_"));
        let globals = pose::globals(&self.data.nodes, [(clip, t)].into_iter());
        self.stand(s, globals, free, pos, face)
    }
    fn stand(&mut self, s: &mut Scene, mut globals: Vec<Mat4>, free: bool, pos: Vec3, face: Vec2) -> Result<()> {
        let hips = globals[self.hips].w_axis;
        let place = Mat4::from_translation(pos)
            // the models look along X
            * Mat4::from_rotation_y((-face.y).atan2(face.x))
            * Mat4::from_translation(Vec3::new(-hips.x, 0., -hips.z));
        globals.iter_mut().for_each(|g| *g = place * *g);
        self.cloth.swing(&self.data.nodes, &mut globals, s.tick);
        self.move_parts(&globals, s, |_, name| {
            let name = name.trim_end_matches("Shape");
            let held = name.ends_with("bi_boR") || name.ends_with("lk_armsR");
            if name.starts_with("staff_") { free } else { !(held && free) }
        })
    }

    fn playing(&self, clips: &[String], tick: u32) -> Vec<Mat4> {
        let seconds = tick as f32 / 60.;
        let on = clips.iter().filter_map(|n| self.data.clips.get(n)).map(|c| (c, seconds % c.duration.max(1. / 60.)));
        pose::globals(&self.data.nodes, on)
    }
    /// Moves what moves in an arena.
    pub fn play(&mut self, clips: &[String], tick: u32) {
        let globals = self.playing(clips, tick);
        let palettes = self.palettes(&globals);
        self.parts.iter_mut().filter(|p| p.moves()).for_each(|p| p.pose(&globals, &palettes));
    }
    fn show(&mut self, s: &mut Scene, clips: &[String], view: &Eye) -> Result<()> {
        let globals = self.playing(clips, s.tick);
        // what moves (plants, flags) costs time even where nobody looks
        self.move_parts(&globals, s, |p, _| p.ball.is_none_or(|b| view.sees(globals[p.node] * p.local, b)))
    }
}

/// What the camera sees.
struct Eye {
    at: Vec3,
    axes: [Vec3; 3],
    /// Of half the picture's width and height, at a distance of one.
    half: [f32; 2],
}
impl Eye {
    fn new(s: &Scene, aspect: f32) -> Self {
        let at = Vec3::from(s.eye);
        let ahead = (Vec3::from(s.target) - at).normalize_or(Vec3::Z);
        let side = ahead.cross(Vec3::Y).normalize_or(Vec3::X);
        let high = (s.fov * 0.5).tan();
        Self { at, axes: [side, side.cross(ahead), ahead], half: [high * aspect, high] }
    }
    fn sees(&self, place: Mat4, (mid, reach): (Vec3, f32)) -> bool {
        let v = place.transform_point3(mid) - self.at;
        let grown = [place.x_axis, place.y_axis, place.z_axis].map(|a| a.truncate().length());
        let reach = reach * grown.into_iter().fold(0., f32::max);
        let [x, y, z] = self.axes.map(|a| v.dot(a));
        let within = |a: f32, half: f32| a.abs() - z * half <= reach * (1. + half * half).sqrt();
        z > -reach && within(x, self.half[0]) && within(y, self.half[1])
    }
}

/// The effects' pictures, one mesh for each picture and way of drawing.
fn effects(s: &mut Scene, quads: &[fx::Quad]) -> Result<()> {
    let (eye, target) = (Vec3::from(s.eye), Vec3::from(s.target));
    for (k, name) in (0..).zip(fx::pictures()) {
        for (glows, surface) in [(false, Surface::Translucent), (true, Surface::Additive)] {
            let these = quads.iter().filter(|q| q.picture == name && q.glows == glows);
            let vertices: Vec<_> = these
                .flat_map(|q| q.corners(eye, target).map(|(pos, uv)| (pos, uv, q.color)))
                .map(|(pos, uv, color)| Vertex {
                    pos: pos.into(),
                    uv,
                    color,
                    material: [1.; 4],
                    normal: [0., 1., 0., 0.],
                })
                .collect();
            if !vertices.is_empty() {
                let id = FX + 2 * k + u32::from(glows);
                let all: Vec<_> = (0..vertices.len() as u32).collect();
                ensure!(scene::mesh(id, FX + k, surface, true, &vertices, &all), "Rejected an effect of {name}");
                s.meshes.push(id);
            }
        }
    }
    Ok(())
}

/// What the shadow's square is drawn around, as small as holds the shadows of all: each pixel in it costs the GPU nine
/// looks at the shadow's picture. The engine's square reaches [`LEAST`] and half the points' distance from their middle.
fn shaded(players: &[Player], toward: [f32; 3]) -> [[f32; 3]; 2] {
    const LEAST: f32 = 2.9;
    // the engine's picture lies across the light: `side` is level, `up` rises to it
    let light = Vec3::from(toward).normalize();
    let side = Vec3::new(light.z, 0., -light.x).normalize_or(Vec3::X);
    let up = light.cross(side);
    let (mut low, mut high) = (Vec2::INFINITY, Vec2::NEG_INFINITY);
    for p in players {
        // from the floor to over the head, as far around as a body reaches
        for height in [0., p.height + 1.9] {
            let at = Vec3::new(p.pos.x, height, p.pos.y);
            let at = Vec2::new(at.dot(side), at.dot(up));
            low = low.min(at - 1.15);
            high = high.max(at + 1.15);
        }
    }
    let mid = (low + high) * 0.5;
    let more = ((high - low).max_element() * 0.5 - LEAST).max(0.);
    // the point of the floor in the middle of that
    let along = up.with_y(0.);
    let mid = side * mid.x + along * (mid.y / along.length_squared().max(1e-6));
    [(mid + side * more).into(), (mid - side * more).into()]
}

#[derive(Default)]
pub struct View {
    slots: [Option<Model>; 5],
    /// Where the camera looks, from how far, how wide and how steeply, while it follows more than two.
    wide: Option<[f32; 5]>,
}
impl View {
    fn arena(&mut self, file: &str, loops: &[String]) -> Result<&mut Model> {
        self.model(0, file, loops, None)
    }
    fn fighter(&mut self, slot: usize, c: &Costume) -> Result<&mut Model> {
        self.model(slot, &c.file, &[], Some(c))
    }
    fn model(&mut self, slot: usize, file: &str, loops: &[String], worn: Option<&Costume>) -> Result<&mut Model> {
        let entry = &mut self.slots[slot];
        if entry.as_ref().is_none_or(|m| m.file != file) {
            *entry = None;
            *entry = Some(Model::load(file, slot, loops, worn)?);
        }
        entry.as_mut().context("Missing model")
    }
    /// Holds everybody who is still in the match in the picture; it moves softly.
    fn follow(&mut self, s: &mut Scene, f: &Fight, aspect: f32) {
        let there: Vec<Vec2> = f.players.iter().filter(|p| p.alive()).map(|p| p.pos).collect();
        let low = there.iter().copied().reduce(Vec2::min).unwrap_or_default();
        let high = there.iter().copied().reduce(Vec2::max).unwrap_or_default();
        let mid = (low + high) * 0.5;
        let away = f.line.perp();
        // from the near wall, or closer when they are close together
        let spread = there.iter().map(|p| p.distance(mid)).fold(0., f32::max);
        let d = (spread * 1.7 + 3.2).max(4.4);
        let eye = (mid + away * d).clamp_length_max(7.3);
        let ahead = (mid - eye).normalize_or(-away);
        let half = there.iter().map(|&p| {
            let depth = (p - eye).dot(ahead).max(1.);
            ((p - eye).perp_dot(ahead).abs() + 0.75) / depth
        });
        // heads below the bars, feet above the lower edge
        let up = 1.9 + 0.12 * d;
        let (mut top, mut bottom) = (f32::MIN, f32::MAX);
        for p in f.players.iter().filter(|p| p.alive()) {
            let depth = (p.pos - eye).dot(ahead).max(1.);
            top = top.max((p.height + 2.2 - up) / depth);
            bottom = bottom.min(-up / depth);
        }
        let wide = (half.fold(0., f32::max) / aspect).max((top - bottom) / 1.45).clamp(0.3, 0.75);
        let aim = [mid.x, mid.y, d, wide, top - 0.52 * wide];
        let now =
            self.wide.filter(|_| f.ticks > 1).map_or(aim, |w| std::array::from_fn(|k| w[k] + (aim[k] - w[k]) * 0.08));
        self.wide = Some(now);
        let mid = Vec2::new(now[0], now[1]);
        let eye = (mid + away * now[2]).clamp_length_max(7.3);
        let up = 1.9 + 0.12 * now[2];
        s.fov = 2. * now[3].atan();
        s.eye = [eye.x, up, eye.y];
        s.target = [mid.x, up + now[4] * eye.distance(mid), mid.y];
    }
    pub(crate) fn draw(&mut self, data: &Catalog, g: &Session, aspect: f32) -> Result<Scene> {
        let mut s = Scene::new([0., 1.45, 4.], [0., 1., 0.], 0.62);
        s.clip = [0.08, 1500.];
        s.background = Some([14, 16, 26]);
        s.ambient = [0.62, 0.61, 0.64];
        let dir = [0.36, 0.84, 0.4];
        s.lights[0] = Light { toward: dir, color: [0.56, 0.52, 0.47] };
        s.lights[1] = Light { toward: [-0.4, 0.44, -0.8], color: [0.22, 0.27, 0.36] };
        s.tick = g.game.as_ref().map_or(g.time, |f| f.ticks);
        if matches!(g.page, Page::Select(_)) {
            s.meshes.push(WALL);
        }
        let mut points = [[0.; 3]; 2];
        if let Some(f) = &g.game {
            if let [a, b] = &f.players[..] {
                let mid = (a.pos + b.pos) * 0.5;
                let distance = a.pos.distance(b.pos);
                let d = ((distance + 2.1) / (aspect * 0.62)).max(3.7);
                // the walls are 7.4 m away at the nearest; from there the picture is wider instead
                let eye = (mid + f.line.perp() * d).clamp_length_max(7.3);
                s.fov = 2. * (0.31f32.tan() * d / eye.distance(mid).max(2.)).atan();
                let high = (a.height + b.height) * 0.28;
                s.eye = [eye.x, 1.2 + 0.1 * (d - 3.7) + high, eye.y];
                s.target = [mid.x, 1.02 + high, mid.y];
            } else {
                self.follow(&mut s, f, aspect);
            }
            points = shaded(&f.players, dir);
            // the places of a larger match before this one
            for (i, slot) in self.slots.iter_mut().enumerate().skip(1) {
                if i > f.players.len() {
                    *slot = None;
                }
            }
            for (i, p) in f.players.iter().enumerate() {
                let c = data.model(g.pick(i));
                let won = p.action == Action::Win;
                let clip = if won { "select".into() } else { format!("motion_{:03}", p.motion) };
                let pos = Vec3::new(p.pos.x, p.height, p.pos.y);
                let Some(h) = p.held else {
                    self.fighter(i + 1, c)?.act(&mut s, &clip, u32::from(p.frame), p.looped(), pos, p.face)?;
                    continue;
                };
                // the motion of who is thrown is in the thrower's file, on bones of either size
                self.fighter(i + 1, c)?;
                let lent = data.model(g.pick(h.by));
                self.fighter(h.by + 1, lent)?;
                let [Some(own), Some(from)] = [i, h.by].map(|k| self.slots[k + 1].as_ref()) else { continue };
                let bones = if c.bones.len() == lent.bones.len() { &lent.bones } else { &lent.other };
                let moment = from.moment(&clip, u32::from(p.frame), false)?;
                let globals = pose::borrowed((&own.data.nodes, &c.bones), (&from.data.nodes, bones), moment);
                self.fighter(i + 1, c)?.stand(&mut s, globals, false, pos, h.face)?;
            }
            let quads = fx::quads(f, &data.effects.cells);
            if let Some(q) = quads.iter().rev().find(|q| q.glows) {
                s.flash = Some(([0.8, 0.5, 0.25].map(|c| c * q.color[3]), q.at.into()));
            }
            effects(&mut s, &quads)?;
        } else if g.page == Page::Gallery {
            let (name, _) = data.model(g.picks[0]).clips[g.clip].about();
            s.eye = [g.zoom * g.yaw.sin(), 1.2, g.zoom * g.yaw.cos()];
            self.fighter(1, data.model(g.picks[0]))?.act(&mut s, name, g.time, true, Vec3::ZERO, Vec2::Y)?;
        } else if let Page::Select(side) = g.page {
            // the fighter stands beside the faces
            let x = if side == 0 { -0.95 } else { 0.95 };
            (s.eye, s.target) = ([x * 1.2, 1.15, 5.6], [x * 1.2, 1.03, 0.]);
            // while the cursor runs over the faces nobody is loaded
            let c = data.model(g.picks[side]);
            if g.time > 12 || self.slots[1].as_ref().is_some_and(|m| m.file == c.file) {
                self.fighter(1, c)?.act(&mut s, "select", g.time.saturating_sub(13), false, Vec3::ZERO, Vec2::Y)?;
            }
        } else {
            let yaw = g.time as f32 * 0.003;
            s.eye = [4.5 * yaw.sin(), 1.5, 4.5 * yaw.cos()];
        }
        if !matches!(g.page, Page::Select(_) | Page::Menu | Page::Clear | Page::Party) {
            let arena = &data.arenas[g.stage()];
            let view = Eye::new(&s, aspect);
            self.arena(&arena.file, &arena.loops)?.show(&mut s, &arena.loops, &view)?;
        }
        if matches!(g.page, Page::Battle | Page::Gallery) {
            s.shadow = Some(Shadow { toward: dir, floor: 0., alpha: 0.5, around: points });
        }
        scene::show(Some(s.clone()));
        Ok(s)
    }
}

/// Whether all of a part lies on the floor at the middle: a piece of a broken floor, a fallen leaf. (The nearest tile in its place
/// reaches 2.8 m.)
fn heaped(at: impl IntoIterator<Item = [f32; 3]>) -> bool {
    at.into_iter().all(|[x, y, z]| x.hypot(z) < 2.6 && y < 0.3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_floors_pieces_at_the_middle_are_told_from_its_tiles() {
        assert!(heaped([[-0.4, 0., -0.5], [1.6, 0.05, 1.5]]));
        assert!(!heaped([[0., -0.05, 0.], [2., 0., 2.]]));
        assert!(!heaped([[-0.1, 0., 0.], [0.1, 1.4, 0.]]));
    }

    #[test]
    fn the_eye_sees_what_is_before_it() {
        let mut s = Scene::new([0., 1., 5.], [0., 1., 0.], 0.6);
        s.fov = 0.6;
        let eye = Eye::new(&s, 1.6);
        let sees = |x, y, z, reach| eye.sees(Mat4::from_translation(Vec3::new(x, y, z)), (Vec3::ZERO, reach));
        assert!(sees(0., 1., 0., 0.1) && sees(2., 1., 0., 0.1) && sees(0., 2., 0., 0.1));
        assert!(!sees(0., 1., 9., 1.) && !sees(4., 1., 0., 0.5) && !sees(0., 4., 0., 0.5));
        // parts of it are in the picture
        assert!(sees(4., 1., 0., 2.) && sees(0., 1., 6., 3.));
        let large = Mat4::from_translation(Vec3::new(4., 1., 0.)) * Mat4::from_scale(Vec3::splat(4.));
        assert!(eye.sees(large, (Vec3::ZERO, 0.5)));
    }
}
