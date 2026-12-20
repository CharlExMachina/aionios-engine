use aion_build::Dev;
use aion_metal::device::{
    Blend, Buffer, Depth, Gpu, IndexBuffer, PipelineDesc, Rate, RenderPipeline, Sampler, Texture,
    TextureDesc, Wrap,
};
use aion_metal::encode::{Encoder, Host, Load, Pass, RenderPass, Target};
use aion_metal::format::Format;
use aion_scene::geometry::{Geometry, Source};
use aion_scene::{Assets, Batch, Frame, Vertex};
use anyhow::{Context, Result, bail};
use half::f16;
use image::{Rgba, RgbaImage};

#[cfg(test)]
mod tests;
mod texture;
mod watch;
mod window;

pub(crate) use window::SceneWindow;

const SHADER: &str = include_str!("metal/scene.metal");
const SAMPLES: u32 = 4;
const SPRITE: usize = 48;
const PLACEMENT: usize = 80;
const BONE: usize = 64;
const PAGE: u64 = 1 << 14;
const CLEAR: [f64; 3] = [0.055, 0.07, 0.14];

struct Mesh {
    vertices: Buffer,
    skin: Option<Buffer>,
    indices: IndexBuffer,
    texture: usize,
}

struct Pipelines {
    sprite: RenderPipeline,
    rigid: RenderPipeline,
    skinned: RenderPipeline,
    sampler: Sampler,
}

struct Streams {
    sprites: Buffer,
    placements: Buffer,
    poses: Buffer,
    copies: Buffer,
}

struct Canvas {
    color: Texture,
    resolve: Texture,
    depth: Texture,
}

struct Art {
    geometry: Geometry,
    images: Vec<RgbaImage>,
}

pub(crate) struct SceneResources {
    meshes: Vec<Option<Mesh>>,
    geometry: Geometry,
    streams: Streams,
    textures: Vec<Texture>,
}

pub struct Offscreen {
    canvas: Canvas,
    readback: Host,
    scene: SceneResources,
    pipelines: Pipelines,
    gpu: Gpu,
}

fn floats<'a>(values: impl IntoIterator<Item = &'a f32>) -> impl Iterator<Item = u8> {
    values.into_iter().flat_map(|v| v.to_le_bytes())
}

fn points(vertices: &[Vertex]) -> Vec<u8> {
    vertices
        .iter()
        .flat_map(|v| floats(v.position.iter().chain(&v.normal).chain(&v.uv)).chain(v.tint))
        .collect()
}

fn grow(gpu: &Gpu, buffer: &mut Buffer, bytes: usize) -> Result<()> {
    if buffer.size() < bytes as u64 {
        *buffer = gpu.buffer((bytes as u64).next_power_of_two())?;
    }
    Ok(())
}

fn paint(
    pass: &mut RenderPass<'_>,
    pipeline: &RenderPipeline,
    sprites: &Buffer,
    textures: &[Texture],
    batches: &[Batch<'_>],
    first: &mut usize,
) -> Result<()> {
    pass.pipeline(pipeline)?;
    for batch in batches.iter().filter(|b| !b.sprites.is_empty()) {
        pass.vertex_buffer(0, sprites, (*first * SPRITE) as u64)?;
        pass.fragment_texture(0, &textures[batch.texture])?;
        pass.draw(6, u32::try_from(batch.sprites.len())?)?;
        *first += batch.sprites.len();
    }
    Ok(())
}

fn upload(gpu: &Gpu, image: RgbaImage) -> Result<Texture> {
    let (width, height) = image.dimensions();
    let chain = texture::levels(image);
    let texture = gpu.texture(TextureDesc {
        width,
        height,
        format: Format::Rgba8Unorm,
        mips: chain.len() as u32,
        samples: 1,
    })?;
    for (level, image) in (0..).zip(&chain) {
        gpu.write_texture(&texture, level, image.as_raw())?;
    }
    Ok(texture)
}

impl Mesh {
    fn new(gpu: &Gpu, mesh: &aion_scene::Mesh, texture: usize) -> Result<Self> {
        let mirror = points(&mesh.vertices);
        let skin = mesh
            .skin
            .as_ref()
            .map(|skin| {
                let weights: Vec<u8> = skin
                    .influences
                    .iter()
                    .flat_map(|i| i.joints.into_iter().chain(floats(&i.weights)))
                    .collect();
                gpu.buffer_with(&weights)
            })
            .transpose()?;
        Ok(Self {
            vertices: gpu.buffer_with(&mirror)?,
            indices: gpu.index_buffer(&mesh.indices, mesh.vertices.len() as u32)?,
            skin,
            texture,
        })
    }
}

impl Pipelines {
    fn new(gpu: &Gpu) -> Result<Self> {
        let library = gpu.library(SHADER)?;
        let pipeline = |vertex: &str,
                        fragment: &str,
                        blend: Option<Blend>,
                        depth: Depth,
                        streams: &[(usize, Rate)]| {
            gpu.render_pipeline(&PipelineDesc {
                library: &library,
                vertex,
                fragment,
                format: Format::Rgba16Float,
                blend,
                depth: Some(depth),
                samples: SAMPLES,
                cull_back: false,
                streams,
            })
        };
        Ok(Self {
            sprite: pipeline(
                "sprite_vertex",
                "sprite_fragment",
                Some(Blend::Normal),
                Depth::Ignore,
                &[(0, Rate::Instance)],
            )?,
            rigid: pipeline(
                "rigid_vertex",
                "model_fragment",
                None,
                Depth::Less,
                &[(0, Rate::Vertex)],
            )?,
            skinned: pipeline(
                "skinned_vertex",
                "model_fragment",
                None,
                Depth::Less,
                &[(0, Rate::Vertex), (2, Rate::Vertex)],
            )?,
            sampler: gpu.sampler(Wrap::Clamp, 1)?,
        })
    }
}

impl Canvas {
    fn new(gpu: &Gpu, width: u32, height: u32) -> Result<Self> {
        let desc = TextureDesc {
            width,
            height,
            format: Format::Rgba16Float,
            mips: 1,
            samples: SAMPLES,
        };
        Ok(Self {
            color: gpu.texture(desc)?,
            resolve: gpu.texture(TextureDesc { samples: 1, ..desc })?,
            depth: gpu.texture(TextureDesc {
                format: Format::Depth32Float,
                ..desc
            })?,
        })
    }
}

impl Art {
    fn decode(assets: &Assets<'_>) -> Result<Self> {
        let geometry = Geometry::new(assets).map_err(anyhow::Error::msg)?;
        let mut images = assets
            .textures
            .iter()
            .enumerate()
            .map(|(index, texture)| texture::decode(index, texture))
            .collect::<Result<Vec<_>>>()?;
        images.push(RgbaImage::from_pixel(1, 1, Rgba([255; 4])));
        Ok(Self { geometry, images })
    }
}

impl SceneResources {
    fn new(gpu: &Gpu, assets: &Assets<'_>, art: Art) -> Result<Self> {
        let Art { geometry, images } = art;
        let blank = images.len() - 1;
        let textures = images
            .into_iter()
            .enumerate()
            .map(|(index, image)| {
                upload(gpu, image).with_context(|| format!("Texture {index} does not fit this GPU"))
            })
            .collect::<Result<Vec<_>>>()?;
        let meshes = assets
            .meshes
            .iter()
            .map(|mesh| {
                (!mesh.indices.is_empty())
                    .then(|| Mesh::new(gpu, mesh, mesh.texture.unwrap_or(blank)))
                    .transpose()
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            meshes,
            geometry,
            streams: Streams {
                sprites: gpu.buffer(PAGE)?,
                placements: gpu.buffer(PAGE)?,
                poses: gpu.buffer(PAGE)?,
                copies: gpu.buffer(PAGE)?,
            },
            textures,
        })
    }

    fn encode(
        &mut self,
        gpu: &Gpu,
        pipelines: &Pipelines,
        canvas: &Canvas,
        frame: &Frame<'_>,
    ) -> Result<Encoder> {
        let plan = self.geometry.update(frame).map_err(anyhow::Error::msg)?;
        let Self {
            meshes,
            streams,
            textures,
            ..
        } = self;
        grow(gpu, &mut streams.sprites, plan.sprites * SPRITE)?;
        grow(gpu, &mut streams.placements, frame.models.len() * PLACEMENT)?;
        grow(gpu, &mut streams.poses, plan.joints * BONE)?;
        grow(gpu, &mut streams.copies, plan.copies)?;
        let sprites: Vec<u8> = frame
            .before
            .iter()
            .chain(&frame.after)
            .flat_map(|batch| floats(batch.sprites.as_flattened()))
            .collect();
        gpu.write(&streams.sprites, 0, &sprites)?;
        let placements: Vec<u8> = frame
            .models
            .iter()
            .flat_map(|model| floats(&model.transform).chain(floats(&frame.camera)))
            .collect();
        gpu.write(&streams.placements, 0, &placements)?;
        let mut poses = Vec::with_capacity(plan.joints * BONE);
        let mut encoder = gpu.encoder()?;
        {
            let [r, g, b] = CLEAR.map(aion_color::from_srgb);
            let mut pass = encoder.render(&Pass {
                color: Target {
                    texture: &canvas.color,
                    resolve: Some(&canvas.resolve),
                    load: Load::Clear([r, g, b, 1.]),
                    store: false,
                },
                depth: Some(&canvas.depth),
                timestamps: None,
            })?;
            pass.viewport([0, 0, canvas.resolve.width(), canvas.resolve.height()])?;
            pass.fragment_sampler(0, &pipelines.sampler)?;
            let mut first = 0;
            paint(
                &mut pass,
                &pipelines.sprite,
                &streams.sprites,
                textures,
                &frame.before,
                &mut first,
            )?;
            for (index, (model, &source)) in frame.models.iter().zip(&plan.sources).enumerate() {
                let Some(mesh) = &mut meshes[model.mesh] else {
                    continue;
                };
                let (vertices, offset) = match source {
                    Source::Mesh => (&mesh.vertices, 0),
                    Source::Copy(at) => {
                        gpu.write(
                            &streams.copies,
                            at as u64,
                            &points(self.geometry.vertices(model)),
                        )?;
                        (&streams.copies, at as u64)
                    }
                };
                match &mesh.skin {
                    Some(weights) => {
                        pass.pipeline(&pipelines.skinned)?;
                        pass.vertex_buffer(2, weights, 0)?;
                        pass.vertex_buffer(3, &streams.poses, poses.len() as u64)?;
                        poses.extend(model.joints.iter().flat_map(floats));
                    }
                    None => pass.pipeline(&pipelines.rigid)?,
                }
                pass.vertex_buffer(0, vertices, offset)?;
                pass.vertex_buffer(1, &streams.placements, (index * PLACEMENT) as u64)?;
                pass.fragment_texture(0, &textures[mesh.texture])?;
                pass.draw_indexed(&mesh.indices)?;
            }
            paint(
                &mut pass,
                &pipelines.sprite,
                &streams.sprites,
                textures,
                &frame.after,
                &mut first,
            )?;
        }
        gpu.write(&streams.poses, 0, &poses)?;
        Ok(encoder)
    }
}

impl Offscreen {
    pub fn new(_: Dev, assets: &Assets<'_>, width: u32, height: u32) -> Result<Self> {
        let art = Art::decode(assets)?;
        let gpu = Gpu::new()?;
        let target = || -> Result<(Canvas, Host)> {
            let canvas = Canvas::new(&gpu, width, height)?;
            let bytes =
                width as usize * height as usize * Format::Rgba16Float.bytes_per_pixel() as usize;
            Ok((canvas, gpu.host(bytes)?))
        };
        let (canvas, readback) = target().with_context(|| {
            format!("The {width}x{height} offscreen target does not fit this GPU")
        })?;
        let scene = SceneResources::new(&gpu, assets, art)?;
        let pipelines = Pipelines::new(&gpu)?;
        Ok(Self {
            canvas,
            readback,
            scene,
            pipelines,
            gpu,
        })
    }

    pub fn draw(&mut self, frame: &Frame<'_>) -> Result<Vec<[f32; 4]>> {
        let Self {
            canvas,
            readback,
            scene,
            pipelines,
            gpu,
        } = self;
        let mut encoder = scene.encode(gpu, pipelines, canvas, frame)?;
        let texels = encoder.read_texture(&canvas.resolve, readback)?;
        gpu.submit(encoder)?.wait()?;
        let pixels: Vec<[f32; 4]> = texels
            .bytes()?
            .as_chunks::<8>()
            .0
            .iter()
            .map(|texel| {
                std::array::from_fn(|c| {
                    f16::from_le_bytes([texel[2 * c], texel[2 * c + 1]]).to_f32()
                })
            })
            .collect();
        if let Some(at) = pixels.iter().position(|p| !p.iter().all(|c| c.is_finite())) {
            let width = canvas.resolve.width() as usize;
            bail!(
                "The frame drew a non-finite color at column {}, row {}",
                at % width,
                at / width
            );
        }
        Ok(pixels)
    }
}
