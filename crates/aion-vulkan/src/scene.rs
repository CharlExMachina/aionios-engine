use crate::Error;
use aion_build::Dev;

pub(crate) const MAX_INSTANCES: usize = 16_384;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instance {
    pub model: [f32; 16],
    pub color: [f32; 4],
    pub grid: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lighting {
    pub sun_direction: [f32; 3],
    pub sun_color: [f32; 3],
    pub sun_strength: f32,
    pub ground: [f32; 3],
    pub sky: [f32; 3],
    pub ambient_strength: f32,
    pub fog_color: [f32; 3],
    pub fog_density: f32,
    pub fog_strength: f32,
}

impl Lighting {
    pub(crate) fn values(self) -> [f32; 19] {
        let [x, y, z] = self.sun_direction;
        let [r, g, b] = self.sun_color;
        let [gr, gg, gb] = self.ground;
        let [sr, sg, sb] = self.sky;
        let [fr, fg, fb] = self.fog_color;
        [
            x,
            y,
            z,
            r,
            g,
            b,
            self.sun_strength,
            gr,
            gg,
            gb,
            sr,
            sg,
            sb,
            self.ambient_strength,
            fr,
            fg,
            fb,
            self.fog_density,
            self.fog_strength,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    pub projection: [f32; 16],
    pub depth_offset: f32,
    pub depth_scale: f32,
    pub lit: bool,
    pub atmosphere: bool,
}

impl Material {
    pub(crate) fn constants(self) -> [f32; 20] {
        let mut constants = [0.0; 20];
        constants[..16].copy_from_slice(&self.projection);
        constants[16] = self.depth_offset;
        constants[17] = self.depth_scale;
        constants[18] = u8::from(self.lit) as f32;
        constants[19] = u8::from(self.atmosphere) as f32;
        constants
    }
}

#[derive(Debug)]
pub(crate) struct Draw {
    pub material: Material,
    pub first: u32,
    pub count: u32,
}

#[derive(Default, Debug)]
pub struct Target {
    pub(crate) clear: [f32; 3],
    pub(crate) draws: Vec<Draw>,
    pub(crate) instances: Vec<Instance>,
    pub(crate) readback: Option<Dev>,
}

impl Target {
    pub fn clear(&mut self, color: [f32; 3]) {
        self.clear = color;
    }

    pub fn draw(
        &mut self,
        material: Material,
        instances: impl IntoIterator<Item = Instance>,
    ) -> Result<(), Error> {
        let first = self.instances.len();
        self.instances
            .extend(instances.into_iter().take(MAX_INSTANCES + 1 - first));
        if self.instances.len() > MAX_INSTANCES {
            self.instances.truncate(first);
            return Err(Error::Capacity);
        }
        let count = self.instances.len() - first;
        if count > 0 {
            self.draws.push(Draw {
                material,
                first: first as u32,
                count: count as u32,
            });
        }
        Ok(())
    }

    pub fn readback(&mut self, dev: Dev) {
        self.readback = Some(dev);
    }

    pub(crate) fn reset(&mut self) {
        self.clear = [0.0; 3];
        self.draws.clear();
        self.instances.clear();
        self.readback = None;
    }
}
