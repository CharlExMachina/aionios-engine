use aion_capture::take::{Action, History};
use aion_core::{replay::hex, world::fingerprint};
use aion_scene::{Batch, Frame, Hud, Matrix, Model, Patch, Sprite, Vertex};
use anyhow::Result;
use glam::{Mat4, Vec3};

#[derive(Clone)]
struct Layer {
    texture: usize,
    sprites: Vec<Sprite>,
}

#[derive(Clone)]
struct Actor {
    instance: u32,
    mesh: usize,
    transform: Matrix,
    joints: Vec<Matrix>,
    patches: Vec<(usize, Vec<Vertex>)>,
}

#[derive(Clone)]
pub struct Picture {
    tick: u64,
    epoch: u64,
    camera: [f32; 4],
    crop: Option<([f32; 2], f32)>,
    pub show_hud: bool,
    before: Vec<Layer>,
    after: Vec<Layer>,
    models: Vec<Actor>,
    pub hud: Hud,
}

fn lerp<const N: usize>(from: &mut [f32; N], to: &[f32; N], weight: f32) {
    for (v, end) in from.iter_mut().zip(to) {
        *v += (*end - *v) * weight;
    }
}

fn blend_transform(from: &mut Matrix, to: &Matrix, weight: f32) {
    let a = Mat4::from_cols_array(from);
    let b = Mat4::from_cols_array(to);
    if a.determinant().abs() < 1e-8 || b.determinant().abs() < 1e-8 {
        return;
    }
    let (s1, q1, t1) = a.to_scale_rotation_translation();
    let (s2, q2, t2) = b.to_scale_rotation_translation();
    let q = q1.normalize().slerp(q2.normalize(), weight);
    *from = Mat4::from_scale_rotation_translation(s1.lerp(s2, weight), q, t1.lerp(t2, weight))
        .to_cols_array();
}

impl Picture {
    pub fn freeze(frame: Frame<'_>) -> Self {
        let layers = |batches: Vec<Batch<'_>>| {
            batches
                .into_iter()
                .map(|b| Layer {
                    texture: b.texture,
                    sprites: b.sprites.to_vec(),
                })
                .collect()
        };
        let models = frame
            .models
            .into_iter()
            .map(|model| Actor {
                mesh: model.mesh,
                instance: model.instance,
                transform: model.transform,
                joints: model.joints,
                patches: model
                    .patches
                    .into_iter()
                    .map(|p| (p.start, p.vertices.to_vec()))
                    .collect(),
            })
            .collect();
        Self {
            tick: frame.tick,
            epoch: frame.epoch,
            camera: frame.camera,
            crop: None,
            show_hud: true,
            before: layers(frame.before),
            after: layers(frame.after),
            models,
            hud: frame.hud,
        }
    }

    pub fn direct(&mut self, history: &History) {
        let markers = &history.markers[..history.markers.partition_point(|m| m.tick <= self.tick)];
        self.show_hud = markers
            .iter()
            .rev()
            .find_map(|m| match m.action {
                Action::Hud { visible } => Some(visible),
                _ => None,
            })
            .unwrap_or(true);
        let Some((center, zoom)) = markers.iter().rev().find_map(|m| match m.action {
            Action::Camera { center, zoom } => Some((center, zoom)),
            _ => None,
        }) else {
            return;
        };
        self.crop = Some((center, zoom));
        for (i, c) in center.into_iter().enumerate() {
            self.camera[i] += c * self.camera[i + 2] * 0.5;
            self.camera[i + 2] /= zoom;
            for sprite in self
                .before
                .iter_mut()
                .chain(&mut self.after)
                .flat_map(|layer| &mut layer.sprites)
            {
                sprite[i] = (sprite[i] - c) * zoom;
                sprite[i + 2] *= zoom;
            }
        }
    }

    pub fn pose(&self) -> Result<String> {
        let poses: Vec<_> = self
            .models
            .iter()
            .map(|m| (m.mesh, m.instance, m.transform, &m.joints, &m.patches))
            .collect();
        Ok(hex(fingerprint(&(self.tick, self.camera, poses))?))
    }

    pub fn view(&self) -> Frame<'_> {
        fn layers(layers: &[Layer]) -> Vec<Batch<'_>> {
            layers
                .iter()
                .map(|b| Batch {
                    texture: b.texture,
                    sprites: &b.sprites,
                })
                .collect()
        }
        Frame {
            full: true,
            tick: self.tick,
            epoch: self.epoch,
            camera: self.camera,
            before: layers(&self.before),
            after: layers(&self.after),
            models: self
                .models
                .iter()
                .map(|m| Model {
                    mesh: m.mesh,
                    instance: m.instance,
                    transform: m.transform,
                    joints: m.joints.clone(),
                    patches: m
                        .patches
                        .iter()
                        .map(|(start, v)| Patch {
                            start: *start,
                            vertices: v,
                        })
                        .collect(),
                })
                .collect(),
            hud: self.hud.clone(),
        }
    }

    pub fn blend(&self, next: &Self, weight: f32) -> Option<Self> {
        if self.crop != next.crop
            || self.epoch != next.epoch
            || self.tick.checked_add(1) != Some(next.tick)
            || self.models.len() != next.models.len()
            || self.models.iter().zip(&next.models).any(|(a, b)| {
                a.mesh != b.mesh || a.instance != b.instance || a.joints.len() != b.joints.len()
            })
        {
            return None;
        }
        let mut result = self.clone();
        lerp(&mut result.camera, &next.camera, weight);
        for (a, b) in result.models.iter_mut().zip(&next.models) {
            blend_transform(&mut a.transform, &b.transform, weight);
            for (source, end) in a.joints.iter_mut().zip(&b.joints) {
                blend_transform(source, end, weight);
            }
            for ((from, vertices), (to, other)) in a.patches.iter_mut().zip(&b.patches) {
                if from == to && vertices.len() == other.len() {
                    for (x, y) in vertices.iter_mut().zip(other) {
                        lerp(&mut x.position, &y.position, weight);
                        lerp(&mut x.normal, &y.normal, weight);
                        x.normal = Vec3::from(x.normal).normalize_or_zero().to_array();
                    }
                }
            }
        }
        for (current, future) in [
            (&mut result.before, &next.before),
            (&mut result.after, &next.after),
        ] {
            for (a, b) in current.iter_mut().zip(future) {
                if a.texture != b.texture || a.sprites.len() != b.sprites.len() {
                    continue;
                }
                for (left, right) in a.sprites.iter_mut().zip(&b.sprites) {
                    if left[4..8] == right[4..8] {
                        lerp(left, right, weight);
                    }
                }
            }
        }
        Some(result)
    }
}
