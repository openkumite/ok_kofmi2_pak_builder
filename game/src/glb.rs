//! What the SDK's glTF loader does not keep: each mesh's material and skeleton.
use anyhow::{Context, Result};
use glam::Mat4;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
pub struct Info {
    pub materials: Vec<Value>,
    nodes: Vec<Node>,
    meshes: Vec<Mesh>,
    #[serde(default)]
    skins: Vec<Skin>,
    accessors: Vec<Accessor>,
    #[serde(rename = "bufferViews")]
    views: Vec<View>,
}
#[derive(Deserialize)]
struct Node {
    mesh: Option<usize>,
    skin: Option<usize>,
}
#[derive(Deserialize)]
struct Mesh {
    primitives: Vec<Primitive>,
}
#[derive(Deserialize)]
struct Primitive {
    material: usize,
}
#[derive(Deserialize)]
struct Skin {
    joints: Vec<usize>,
    #[serde(rename = "inverseBindMatrices")]
    inverse: usize,
}
#[derive(Deserialize)]
struct Accessor {
    #[serde(rename = "bufferView")]
    view: usize,
}
#[derive(Deserialize)]
struct View {
    #[serde(rename = "byteOffset", default)]
    offset: usize,
}

impl Info {
    pub fn read(bytes: &[u8]) -> Result<Self> {
        let len = bytes.get(12..16).context("short GLB")?;
        let n = u32::from_le_bytes(len.try_into()?) as usize;
        Ok(serde_json::from_slice(bytes.get(20..20 + n).context("short GLB JSON")?)?)
    }

    /// The material of part `k` of a node's mesh, and the node's skeleton.
    pub fn part(&self, node: usize, k: usize) -> Result<(usize, Option<usize>)> {
        let n = self.nodes.get(node).context("missing node")?;
        let mesh = n.mesh.and_then(|m| self.meshes.get(m)).context("node without a mesh")?;
        Ok((mesh.primitives.get(k).context("missing part")?.material, n.skin))
    }

    /// Of each skeleton, the nodes and the matrices that bring a vertex to them.
    pub fn skins(&self, bytes: &[u8]) -> Result<Vec<Vec<(usize, Mat4)>>> {
        let json = u32::from_le_bytes(bytes.get(12..16).context("short GLB")?.try_into()?) as usize;
        let bin = bytes.get(28 + json..).context("GLB without data")?;
        let one = |s: &Skin| -> Result<Vec<(usize, Mat4)>> {
            let view = self.accessors.get(s.inverse).and_then(|a| self.views.get(a.view)).context("bad skeleton")?;
            let data = bin.get(view.offset..view.offset + 64 * s.joints.len()).context("short skeleton")?;
            let matrix = |b: &[u8; 64]| {
                let mut m = [0.; 16];
                for (x, b) in m.iter_mut().zip(b.as_chunks::<4>().0) {
                    *x = f32::from_le_bytes(*b);
                }
                Mat4::from_cols_array(&m)
            };
            Ok(s.joints.iter().copied().zip(data.as_chunks::<64>().0.iter().map(matrix)).collect())
        };
        self.skins.iter().map(one).collect()
    }
}
