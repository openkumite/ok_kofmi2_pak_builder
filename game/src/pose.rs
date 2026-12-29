//! Where a fighter's bones are in a motion, for the picture and for the hits of a guest among other games' fighters.
use glam::Mat4;
use kumite_assets::console::formats::gltf_model::{self as model, Clip, Node, Track};

/// The nodes, moved by these clips at these seconds.
fn moved<'a>(nodes: &[Node], clips: impl Iterator<Item = (&'a Clip, f32)>) -> Vec<Node> {
    // (without their names, which take longer to copy than all else)
    let bare = |n: &Node| Node { name: String::new(), ..*n };
    let mut nodes: Vec<_> = nodes.iter().map(bare).collect();
    for (clip, t) in clips {
        for ch in &clip.channels {
            let (a, b, f) = model::sample_index(&ch.times, t);
            let n = &mut nodes[ch.node];
            match &ch.track {
                Track::T(v) => n.t = v[a].lerp(v[b], f),
                Track::R(v) => n.r = v[a].slerp(v[b], f),
                Track::S(v) => n.s = v[a].lerp(v[b], f),
            }
        }
    }
    nodes
}
/// The places of all nodes, moved by these clips at these seconds.
pub fn globals<'a>(nodes: &[Node], clips: impl Iterator<Item = (&'a Clip, f32)>) -> Vec<Mat4> {
    model::rest_globals(&moved(nodes, clips))
}
/// Those of a body whose bones turn as another one's do in a clip. Only the first three bones, which carry the body about,
/// also go where the clip has them: the others keep their own lengths.
pub fn borrowed(
    (nodes, own): (&[Node], &[Option<usize>]),
    (others, theirs): (&[Node], &[Option<usize>]),
    moment: (&Clip, f32),
) -> Vec<Mat4> {
    let there = moved(others, [moment].into_iter());
    let mut here = moved(nodes, [].into_iter());
    for (k, (a, b)) in own.iter().zip(theirs).enumerate() {
        let (Some(a), Some(b)) = (*a, *b) else { continue };
        here[a].r = there[b].r;
        if k < 3 {
            here[a].t = there[b].t;
        }
    }
    model::rest_globals(&here)
}

/// The bones that a hit names, by the bits of its limbs: the trunk and the head, then each arm and leg, the right one first.
pub const LIMBS: [&str; 16] = [
    " Pelvis",
    " Spine1",
    " Spine2",
    " Head",
    " R UpperArm",
    " R ForeArm",
    " R Hand",
    " L UpperArm",
    " L ForeArm",
    " L Hand",
    " R Thigh",
    " R Calf",
    " R Foot",
    " L Thigh",
    " L Calf",
    " L Foot",
];

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Quat, Vec3};

    #[test]
    fn a_borrowed_pose_turns_the_bones_and_keeps_their_lengths() {
        let node = |name: &str, parent, long: f32| Node {
            name: name.into(),
            parent,
            t: Vec3::Y * long,
            r: Quat::IDENTITY,
            s: Vec3::ONE,
        };
        let body = |long| (0..5).map(|i| node("", (i > 0).then(|| i - 1), long)).collect::<Vec<_>>();
        let (small, large) = (body(1.), body(2.));
        let turn = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let mut clip = Clip { duration: 1., channels: vec![] };
        for (node, track) in [(0, Track::T(vec![Vec3::Y * 3.])), (3, Track::R(vec![turn]))] {
            clip.channels.push(model::Channel { node, times: vec![0.], track });
        }
        let bones: Vec<_> = (0..5).map(Some).collect();
        let g = borrowed((&small, &bones), (&large, &bones), (&clip, 0.));
        // the first three go where the clip has them (3 + 2 + 2), then come this body's own lengths, the last one turned
        assert!((g[3].w_axis.truncate() - Vec3::Y * 8.).length() < 1e-4, "{}", g[3].w_axis);
        assert!((g[4].w_axis.truncate() - Vec3::new(-1., 8., 0.)).length() < 1e-4, "{}", g[4].w_axis);
    }
}
