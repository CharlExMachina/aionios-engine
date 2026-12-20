use crate::{Assets, Frame, Mesh, Model, Vertex};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Shape {
    vertices: usize,
    joints: usize,
    drawn: bool,
}

fn shape(index: usize, mesh: &Mesh, textures: usize) -> Result<Shape, String> {
    let n = mesh.vertices.len();
    if mesh.texture.is_some_and(|t| t >= textures)
        || !mesh.indices.len().is_multiple_of(3)
        || u32::try_from(mesh.indices.len()).is_err()
        || mesh.indices.iter().any(|&v| v as usize >= n)
    {
        return Err(format!("Invalid texture or triangle in mesh {index}"));
    }
    let joints = match &mesh.skin {
        Some(skin)
            if skin.influences.len() != n
                || !(1..=256).contains(&skin.joints)
                || skin
                    .influences
                    .iter()
                    .any(|s| s.joints.iter().any(|&j| usize::from(j) >= skin.joints)) =>
        {
            return Err(format!("Invalid skin in mesh {index}"));
        }
        Some(skin) => skin.joints,
        None => 0,
    };
    Ok(Shape {
        vertices: n,
        joints,
        drawn: !mesh.indices.is_empty(),
    })
}

pub(crate) fn validate_frame(frame: &Frame<'_>) -> Result<(), &'static str> {
    if frame
        .before
        .iter()
        .chain(&frame.after)
        .any(|batch| batch.sprites.as_flattened().iter().any(|v| !v.is_finite()))
    {
        return Err("Nonfinite sprite value");
    }
    let mut seen = BTreeSet::new();
    for model in &frame.models {
        if !seen.insert((model.mesh, model.instance)) {
            return Err("Invalid model instance");
        }
    }
    Ok(())
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Source {
    Mesh,
    Copy(usize),
}

#[derive(Debug)]
pub struct Layout {
    pub sprites: usize,
    pub joints: usize,
    pub poses: usize,
    pub copies: usize,
    pub sources: Vec<Source>,
}

pub struct Geometry {
    textures: usize,
    shapes: Vec<Shape>,
    base: Vec<Vec<Vertex>>,
    poses: BTreeMap<(usize, u32), Vec<Vertex>>,
    epoch: u64,
}

impl Geometry {
    pub fn new(assets: &Assets<'_>) -> Result<Self, String> {
        let textures = assets.textures.len();
        let shapes = assets
            .meshes
            .iter()
            .enumerate()
            .map(|(i, mesh)| shape(i, mesh, textures))
            .collect::<Result<_, _>>()?;
        let base = assets
            .meshes
            .iter()
            .map(|mesh| mesh.vertices.clone())
            .collect();
        Ok(Self {
            textures,
            shapes,
            base,
            poses: BTreeMap::new(),
            epoch: 0,
        })
    }

    fn validate(&self, frame: &Frame<'_>) -> Result<Layout, &'static str> {
        validate_frame(frame)?;
        let mut sprites = 0usize;
        for batch in frame.before.iter().chain(&frame.after) {
            if batch.texture >= self.textures {
                return Err("Missing sprite texture");
            }
            sprites = sprites
                .checked_add(batch.sprites.len())
                .filter(|&n| u32::try_from(n).is_ok())
                .ok_or("Too many sprites")?;
        }
        let mut layout = Layout {
            sprites,
            joints: 0,
            poses: 0,
            copies: 0,
            sources: Vec::with_capacity(frame.models.len()),
        };
        for model in &frame.models {
            let shape = self.shapes.get(model.mesh).ok_or("Missing model mesh")?;
            if model.joints.len() != shape.joints {
                return Err("Model and pose do not match");
            }
            if model.patches.iter().any(|patch| {
                patch
                    .start
                    .checked_add(patch.vertices.len())
                    .is_none_or(|end| end > shape.vertices)
            }) {
                return Err("Pose exceeds model bounds");
            }
            if shape.joints > 0 {
                layout.poses += 1;
                layout.joints += shape.joints;
            }
            let previous = !frame.full
                && frame.epoch == self.epoch
                && self.poses.contains_key(&(model.mesh, model.instance));
            let source = if shape.drawn && (previous || !model.patches.is_empty()) {
                let offset = layout.copies;
                let bytes = shape
                    .vertices
                    .checked_mul(size_of::<Vertex>())
                    .ok_or("Pose buffer overflow")?;
                layout.copies = offset.checked_add(bytes).ok_or("Pose buffer overflow")?;
                Source::Copy(offset)
            } else {
                Source::Mesh
            };
            layout.sources.push(source);
        }
        Ok(layout)
    }

    pub fn update(&mut self, frame: &Frame<'_>) -> Result<Layout, &'static str> {
        let layout = self.validate(frame)?;
        let reset = frame.full || frame.epoch != self.epoch;
        let mut previous = std::mem::take(&mut self.poses);
        for (model, source) in frame.models.iter().zip(&layout.sources) {
            if let Source::Copy(_) = source {
                let key = (model.mesh, model.instance);
                let mut vertices = previous.remove(&key).unwrap_or_default();
                if reset || vertices.is_empty() {
                    vertices.clone_from(&self.base[model.mesh]);
                }
                for patch in &model.patches {
                    vertices[patch.start..patch.start + patch.vertices.len()]
                        .copy_from_slice(patch.vertices);
                }
                self.poses.insert(key, vertices);
            }
        }
        self.epoch = frame.epoch;
        Ok(layout)
    }

    pub fn vertices(&self, model: &Model<'_>) -> &[Vertex] {
        self.poses
            .get(&(model.mesh, model.instance))
            .unwrap_or(&self.base[model.mesh])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Influence, Skin};

    #[test]
    fn assets_with_bad_triangles_or_skins_are_rejected() {
        let vertex = Vertex {
            position: [0.; 3],
            normal: [0.; 3],
            uv: [0.; 2],
            tint: [0; 4],
        };
        let mesh = |indices: Vec<u32>, skin: Option<Skin>, texture: Option<usize>| Mesh {
            texture,
            vertices: vec![vertex; 3],
            skin,
            indices,
        };
        let skin = |joints: usize, index: u8, count: usize| Skin {
            joints,
            influences: (0..count)
                .map(|_| Influence {
                    joints: [index, 0, 0, 0],
                    weights: [1., 0., 0., 0.],
                })
                .collect(),
        };
        let reject = |mesh: Mesh, reason: &str| {
            assert!(matches!(
                shape(2, &mesh, 1),
                Err(r) if r == reason
            ));
        };
        let triangle = "Invalid texture or triangle in mesh 2";
        reject(mesh(vec![0, 1], None, None), triangle);
        reject(mesh(vec![0, 1, 3], None, None), triangle);
        reject(mesh(vec![0, 1, 2], None, Some(1)), triangle);
        let skinned = "Invalid skin in mesh 2";
        reject(mesh(vec![0, 1, 2], Some(skin(2, 0, 2)), None), skinned);
        reject(mesh(vec![0, 1, 2], Some(skin(0, 0, 3)), None), skinned);
        reject(mesh(vec![0, 1, 2], Some(skin(257, 0, 3)), None), skinned);
        reject(mesh(vec![0, 1, 2], Some(skin(2, 2, 3)), None), skinned);
        assert_eq!(
            shape(0, &mesh(vec![0, 1, 2], Some(skin(2, 1, 3)), Some(0)), 1).unwrap(),
            Shape {
                vertices: 3,
                joints: 2,
                drawn: true
            }
        );
        assert_eq!(
            shape(0, &mesh(Vec::new(), None, None), 0).unwrap(),
            Shape {
                vertices: 3,
                joints: 0,
                drawn: false
            }
        );
    }

    fn model<'a>(instance: u32, patches: Vec<crate::Patch<'a>>) -> Model<'a> {
        Model {
            instance,
            mesh: 0,
            transform: [0.; 16],
            joints: vec![],
            patches,
        }
    }
    fn frame<'a>(models: Vec<Model<'a>>) -> Frame<'a> {
        Frame {
            full: false,
            tick: 0,
            epoch: 0,
            camera: [0.; 4],
            before: vec![],
            after: vec![],
            models,
            hud: crate::Hud::default(),
        }
    }

    #[test]
    fn each_instance_restarts_from_the_asset_after_absence_a_full_frame_or_recovery() {
        let base = Vertex {
            position: [0.; 3],
            normal: [0.; 3],
            uv: [0.; 2],
            tint: [0; 4],
        };
        let a = Vertex {
            tint: [1; 4],
            ..base
        };
        let b = Vertex {
            tint: [2; 4],
            ..base
        };
        let meshes = [Mesh {
            texture: None,
            indices: vec![0, 1, 2],
            vertices: vec![base; 3],
            skin: None,
        }];
        let assets = Assets {
            title: "town",
            controls: &[],
            textures: vec![],
            meshes: &meshes,
        };
        let mut g = Geometry::new(&assets).unwrap();
        let patch = |start, vertex| crate::Patch {
            start,
            vertices: std::slice::from_ref(vertex),
        };
        let first = frame(vec![
            model(41, vec![patch(0, &a)]),
            model(36, vec![patch(1, &b)]),
            model(5, vec![]),
        ]);
        let layout = g.update(&first).unwrap();
        assert_eq!(
            layout.sources,
            vec![Source::Copy(0), Source::Copy(108), Source::Mesh]
        );
        assert_eq!(layout.copies, 216);
        let mut delta = frame(vec![model(36, vec![patch(0, &a)]), model(41, vec![])]);
        g.update(&delta).unwrap();
        assert_eq!(g.vertices(&delta.models[0]), [a, b, base]);
        assert_eq!(g.vertices(&delta.models[1]), [a, base, base]);
        let mut bad = frame(vec![model(36, vec![patch(0, &b)]), model(36, vec![])]);
        bad.full = true;
        assert_eq!(g.update(&bad).unwrap_err(), "Invalid model instance");
        bad.models[1] = model(41, vec![patch(usize::MAX, &a)]);
        assert_eq!(g.update(&bad).unwrap_err(), "Pose exceeds model bounds");
        bad.models[1].mesh = 7;
        assert_eq!(g.update(&bad).unwrap_err(), "Missing model mesh");
        bad.models.clear();
        bad.before.push(crate::Batch {
            texture: 0,
            sprites: &[],
        });
        assert_eq!(g.update(&bad).unwrap_err(), "Missing sprite texture");
        assert_eq!(g.vertices(&delta.models[0]), [a, b, base]);
        let absent = frame(vec![model(36, vec![])]);
        g.update(&absent).unwrap();
        g.update(&delta).unwrap();
        assert_eq!(g.vertices(&delta.models[0]), [a, b, base]);
        assert_eq!(g.vertices(&delta.models[1]), [base; 3]);
        delta.full = true;
        g.update(&delta).unwrap();
        assert_eq!(g.vertices(&delta.models[0]), [a, base, base]);
        delta.full = false;
        delta.epoch = 1;
        delta.models[0].patches.clear();
        assert_eq!(g.update(&delta).unwrap().copies, 0);
        assert_eq!(g.vertices(&delta.models[0]), [base; 3]);
    }
}
