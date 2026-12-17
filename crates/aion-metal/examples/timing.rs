fn main() -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    measure::run()?;
    Ok(())
}

#[cfg(target_os = "macos")]
mod measure {
    use aion_metal::device::{Gpu, PipelineDesc, TextureDesc};
    use aion_metal::encode::{Load, Pass, Target};
    use aion_metal::{format::Format, timing};
    use anyhow::{Result, ensure};
    use timing::GpuTimer;

    const SHADER: &str = r#"
#include <metal_stdlib>
using namespace metal;
struct Input {
    float4 pos [[position]];
    uint steps [[flat]];
};
vertex Input vs(uint i [[vertex_id]], constant uint& steps [[buffer(0)]]) {
    const float2 v[3] = {float2(-1., -1.), float2(3., -1.), float2(-1., 3.)};
    Input o;
    o.pos = float4(v[i], 0., 1.);
    o.steps = steps;
    return o;
}
fragment float4 fs(Input input [[stage_in]]) {
    float4 v = fract(input.pos.xyxy * float4(.02, .009, .053, .014));
    for (uint i = 0u; i < input.steps; i++) {
        v = fract(v * v.zwxy + float4(.763, .105, .829, .345));
    }
    return v;
}
"#;

    pub fn run() -> Result<()> {
        let gpu = Gpu::new()?;
        let Some(mut timer) = GpuTimer::new(&gpu, 2) else {
            anyhow::bail!("No GPU timestamps on {}", gpu.info.name)
        };
        let format = Format::Rgba16Float;
        let target = gpu.texture(TextureDesc {
            width: 384,
            height: 384,
            format,
            mips: 1,
            samples: 1,
        })?;
        let library = gpu.library(SHADER)?;
        let pipeline = gpu.render_pipeline(&PipelineDesc {
            library: &library,
            vertex: "vs",
            fragment: "fs",
            format,
            blend: None,
            depth: None,
            samples: 1,
            cull_back: false,
            streams: &[],
        })?;
        let isolate = std::env::args().any(|s| s == "--isolate");
        let loads = [16, 256, 1024, 4096];
        let steps = loads
            .map(|n: u32| gpu.buffer_with(&n.to_le_bytes()))
            .into_iter()
            .collect::<Result<Vec<_>>>()?;
        let mut samples = [const { Vec::<u64>::new() }; 4];
        let mut spans = samples.clone();
        let mut fixed = samples.clone();
        let mut index = 0;
        for batch in 0..44 {
            for load in &steps {
                ensure!(timer.begin(index), "slot not released after drain");
                let mut encoder = gpu.encoder()?;
                for (label, steps) in [("load", load), ("fixed", &steps[0])] {
                    let mut pass = encoder.render(&Pass {
                        color: Target {
                            texture: &target,
                            resolve: None,
                            load: Load::Clear([0., 0., 0., 1.]),
                            store: true,
                        },
                        depth: None,
                        timestamps: timer.pass(label),
                    })?;
                    pass.pipeline(&pipeline)?;
                    pass.vertex_buffer(0, steps, 0)?;
                    pass.draw(3, 1)?;
                    drop(pass);
                    if isolate {
                        timing::finish_isolated_pass(&gpu, &mut encoder)?;
                    }
                }
                timer.resolve(&encoder);
                gpu.submit(encoder)?;

                index += 1;
            }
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
            timer.collect_with(|_| panic!("timing emitted twice"));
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
}
