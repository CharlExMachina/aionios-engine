//! A Metal-only device. There is deliberately no fallback to GL or Vulkan:
//! a host that cannot get Metal reports the error instead of silently
//! presenting through another API.
use anyhow::{Context, Result, ensure};
use wgpu as gpu;

pub struct Gpu {
    pub instance: gpu::Instance,
    pub adapter: gpu::Adapter,
    pub device: gpu::Device,
    pub queue: gpu::Queue,
    pub info: gpu::AdapterInfo,
    /// `TIMESTAMP_QUERY` was granted. Pass timings are available.
    pub timestamps: bool,
}

/// An instance restricted to the Metal backend. Debug-layer flags still
/// follow `WGPU_*` environment variables.
pub fn instance() -> gpu::Instance {
    let mut desc = gpu::InstanceDescriptor::new_without_display_handle_from_env();
    desc.backends = gpu::Backends::METAL;
    gpu::Instance::new(desc)
}

impl Gpu {
    /// Choose the high-performance Metal adapter compatible with `surface`
    /// (or any Metal adapter for offscreen work) and request its full limits.
    pub async fn new(instance: gpu::Instance, surface: Option<&gpu::Surface<'_>>) -> Result<Self> {
        let adapter = instance
            .request_adapter(&gpu::RequestAdapterOptions {
                power_preference: gpu::PowerPreference::HighPerformance,
                force_fallback_adapter: false,
                compatible_surface: surface,
                apply_limit_buckets: false,
            })
            .await
            .context("no Metal adapter")?;
        let info = adapter.get_info();
        ensure!(
            info.backend == gpu::Backend::Metal,
            "adapter {} uses {:?}, not Metal",
            info.name,
            info.backend
        );
        let wanted = gpu::Features::TIMESTAMP_QUERY
            | gpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS
            | gpu::Features::FLOAT32_FILTERABLE;
        let features = adapter.features() & wanted;
        let (device, queue) = adapter
            .request_device(&gpu::DeviceDescriptor {
                label: Some("Aionios Metal"),
                required_features: features,
                required_limits: adapter.limits(),
                ..Default::default()
            })
            .await
            .context("requesting Metal device")?;
        Ok(Self {
            timestamps: features.contains(gpu::Features::TIMESTAMP_QUERY),
            instance,
            adapter,
            device,
            queue,
            info,
        })
    }

    /// Block until submitted work finishes. For capture and teardown only.
    pub fn wait(&self) -> Result<()> {
        self.device.poll(gpu::PollType::wait_indefinitely())?;
        Ok(())
    }
}
