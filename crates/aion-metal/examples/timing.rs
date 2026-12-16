use aion_metal::{device, timing, wgpu};
use anyhow::{Result, ensure};
use timing::GpuTimer;

// The loop count enters the shader via first_instance. Each dependent
// FMA changes the next iteration, and the result goes to a real attachment.
const SHADER: &str = r#"
struct Input {
    @builtin(position) pos: vec4f,
    @location(0) @interpolate(flat) steps: u32
}
@vertex fn vs(@builtin(vertex_index) i:u32,@builtin(instance_index) count:u32) -> Input {
    let v=array<vec2f,3>(vec2f(-1,-1),vec2f(3,-1),vec2f(-1,3));
    return Input(vec4f(v[i],0,1),count);
}
@fragment fn fs(input:Input) -> @location(0) vec4f {
    var v=fract(input.pos.xyxy*vec4f(.02,.009,.053,.014));
    for(var i=0u;i<input.steps;i++){
        v=fract(v*v.zwxy+vec4f(.763,.105,.829,.345));
    }
    return v;
}
"#;

fn main() -> Result<()> {
    let gpu = pollster::block_on(device::Gpu::new(device::instance(), None))?;
    let Some(mut timer) = GpuTimer::new(&gpu, 2) else {
        anyhow::bail!("No GPU timestamps on {}", gpu.info.name)
    };
    let d = &gpu.device;
    let format = wgpu::TextureFormat::Rgba16Float;
    let target = d
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("Timing test"),
            size: wgpu::Extent3d {
                width: 384,
                height: 384,
                depth_or_array_layers: 1,
            },
            dimension: wgpu::TextureDimension::D2,
            format,
            mip_level_count: 1,
            sample_count: 1,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&Default::default());
    let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let pipeline = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Counter check"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs"),
            targets: &[Some(format.into())],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });
    let isolate = std::env::args().any(|s| s == "--isolate");
    let loads = [16, 256, 1024, 4096];
    let mut samples = [const { Vec::<u64>::new() }; 4];
    let mut spans = samples.clone();
    let mut fixed = samples.clone();
    let mut index = 0;
    for batch in 0..44 {
        // Four in-flight submissions followed by a single poll. With the
        // old latest-only view three of four records could disappear.
        for load in loads {
            ensure!(timer.begin(index), "slot not released after drain");
            let mut encoder = d.create_command_encoder(&Default::default());
            for (label, steps) in [("load", load), ("fixed", 16)] {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(label),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &target,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    timestamp_writes: timer.pass(label),
                    ..Default::default()
                });
                pass.set_pipeline(&pipeline);
                pass.draw(0..3, steps..steps + 1);
                drop(pass);
                if isolate {
                    timing::finish_isolated_pass(&gpu, &mut encoder)?;
                }
            }
            timer.resolve(&mut encoder);
            gpu.queue.submit(Some(encoder.finish()));

            index += 1;
        }
        // A test-only synchronization point. The player polls without waiting.
        gpu.wait()?;
        let mut results = Vec::new();
        timer.drain(&gpu, |s| results.push(s))?;
        results.sort_by_key(|r| r.frame);
        ensure!(
            results.len() == 4,
            "expected 4 records, got {}",
            results.len()
        );
        for (i, r) in results.into_iter().enumerate() {
            ensure!(
                r.frame == batch * 4 + i as u64
                    && r.passes.len() == 2
                    && r.passes[0].name == "load",
                "missing or stale sample"
            );
            if batch < 4 {
                continue;
            }
            if let Some(ns) = r.passes[0].nanoseconds {
                samples[i].push(ns)
            }
            if let Some(ns) = r.passes[1].nanoseconds {
                fixed[i].push(ns)
            }
            if let Some(ns) = r.span_ns {
                spans[i].push(ns)
            }
        }
        timer.collect_with(&gpu, |_| panic!("timing emitted twice"));
    }
    let mut medians = [0; 4];
    for i in 0..4 {
        ensure!(
            samples[i].len() >= 38 && spans[i].len() >= 38,
            "insufficient coverage {:?} {:?}",
            samples.each_ref().map(|x| x.len()),
            spans.each_ref().map(|x| x.len())
        );
        samples[i].sort_unstable();
        spans[i].sort_unstable();
        fixed[i].sort_unstable();
        ensure!(fixed[i].len() >= 38, "second pass readings missing");
        medians[i] = samples[i][samples[i].len() / 2];
        println!(
            "{{\"iterations\":{},\"samples\":{},\"medianNs\":{},\"spanMedianNs\":{},\"fixedMedianNs\":{},\"isolated\":{}}}",
            loads[i],
            samples[i].len(),
            medians[i],
            spans[i][spans[i].len() / 2],
            fixed[i][fixed[i].len() / 2],
            isolate
        );
    }
    ensure!(
        medians[3] > medians[1] * 3 && medians[2] > medians[1],
        "known load not detected"
    );
    if isolate {
        ensure!(
            medians[3] > fixed[3][fixed[3].len() / 2] * 8,
            "fixed pass absorbed previous work"
        );
    }
    Ok(())
}
