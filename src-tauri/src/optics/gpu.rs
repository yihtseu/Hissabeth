// SPDX-License-Identifier: GPL-3.0-or-later
// Optional cross-platform GPU compute backend (Vulkan / Metal / DX12 via wgpu).

#[cfg(not(target_arch = "wasm32"))]
use super::gpu_shaders::{
    ANGULAR_SPECTRUM_WGSL, FFT2D_WGSL, HUYGENS_WGSL, RESAMPLE_WGSL, WEIGHTED_DFT_WGSL,
};
use std::sync::atomic::{AtomicU8, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Mutex, OnceLock};

/// User-selected compute backend policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ComputeBackend {
    /// Use a hardware GPU when available and the workload is large enough; otherwise CPU.
    Auto = 0,
    /// Prefer a hardware GPU whenever available (even on smaller workloads), falling back to CPU.
    Gpu = 1,
    /// Strictly run on CPU in f64 without initializing any GPU adapter.
    Cpu = 2,
}

impl ComputeBackend {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "gpu" => Some(Self::Gpu),
            "cpu" => Some(Self::Cpu),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Gpu => "gpu",
            Self::Cpu => "cpu",
        }
    }

    fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Gpu,
            2 => Self::Cpu,
            _ => Self::Auto,
        }
    }
}

// Unit tests check f64 results, so they take the CPU path on every platform
// whatever adapter the machine has; the f32 kernels are compared against the
// CPU reference by the `*_when_available` tests, which call them directly.
#[cfg(not(test))]
const DEFAULT_BACKEND: ComputeBackend = ComputeBackend::Auto;
#[cfg(test)]
const DEFAULT_BACKEND: ComputeBackend = ComputeBackend::Cpu;

static CONFIGURED_BACKEND: AtomicU8 = AtomicU8::new(DEFAULT_BACKEND as u8);

/// Updates the configured backend policy (called on startup and whenever preferences change).
pub fn set_configured_backend(backend: ComputeBackend) {
    CONFIGURED_BACKEND.store(backend as u8, Ordering::Relaxed);
}

/// Updates the configured backend policy from a preference string, defaulting to `Auto`.
pub fn set_configured_backend_str(value: &str) {
    set_configured_backend(ComputeBackend::parse(value).unwrap_or(ComputeBackend::Auto));
}

pub fn configured_backend() -> ComputeBackend {
    ComputeBackend::from_u8(CONFIGURED_BACKEND.load(Ordering::Relaxed))
}

fn env_override() -> Option<(String, ComputeBackend)> {
    let raw = std::env::var("HISSABETH_BACKEND").ok()?;
    let parsed = ComputeBackend::parse(&raw)?;
    Some((raw, parsed))
}

/// Active backend policy after applying any `HISSABETH_BACKEND` environment override.
pub fn effective_backend() -> ComputeBackend {
    env_override()
        .map(|(_, backend)| backend)
        .unwrap_or_else(configured_backend)
}

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComputeDeviceInfo {
    pub available: bool,
    pub name: Option<String>,
    pub backend: Option<String>,
    pub device_type: Option<String>,
    pub cpu_threads: usize,
    pub configured: &'static str,
    pub effective: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub env_override: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[cfg(target_arch = "wasm32")]
mod wasm_gpu {
    use super::*;

    pub fn detect_device() -> ComputeDeviceInfo {
        let configured = configured_backend();
        let env = env_override();
        let effective = env.as_ref().map(|(_, b)| *b).unwrap_or(configured);
        ComputeDeviceInfo {
            available: false,
            name: None,
            backend: None,
            device_type: None,
            cpu_threads: 1,
            configured: configured.as_str(),
            effective: effective.as_str(),
            env_override: env.map(|(raw, _)| raw),
            reason: Some("GPU compute is unavailable in WebAssembly; running on CPU.".into()),
        }
    }

    pub(crate) fn will_attempt_resample(_batch: usize, _in_len: usize, _out_len: usize) -> bool {
        false
    }

    pub(crate) fn will_attempt_propagate(_nx: usize, _ny: usize) -> bool {
        false
    }

    pub(crate) fn try_huygens_psf_intensity(
        _valid_pupils: &[(f64, f64, f64)],
        _size: usize,
        _pixel: f64,
        _scale: f64,
    ) -> Option<Vec<f64>> {
        None
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_trigonometric_resample_pass(
        _spectra: &[[f32; 2]],
        _batch: usize,
        _in_len: usize,
        _out_len: usize,
        _pos_scale: f64,
        _p0: f64,
        _pb: f64,
        _pj: f64,
        _min_pos: f64,
        _max_pos: f64,
    ) -> Option<Vec<[f64; 2]>> {
        None
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_propagate_angular_spectrum(
        _field: &[[f32; 2]],
        _nx: usize,
        _ny: usize,
        _pitch: f64,
        _to_physical: [[f64; 2]; 2],
        _limit: [f64; 2],
        _length: f64,
        _wavelength: f64,
    ) -> Option<(Vec<[f64; 2]>, f64, f64)> {
        None
    }

    pub(crate) fn try_weighted_dft_1d(
        _samples: &[(f64, f64)],
        _step: f64,
        _num_freqs: usize,
    ) -> Option<Vec<[f64; 2]>> {
        None
    }
}

#[cfg(target_arch = "wasm32")]
pub use wasm_gpu::detect_device;
#[cfg(target_arch = "wasm32")]
pub(crate) use wasm_gpu::{
    try_huygens_psf_intensity, try_propagate_angular_spectrum, try_trigonometric_resample_pass,
    try_weighted_dft_1d, will_attempt_propagate, will_attempt_resample,
};

#[cfg(not(target_arch = "wasm32"))]
mod native_gpu {
    use super::*;

    #[derive(Clone, Debug)]
    struct AdapterSummary {
        name: String,
        backend: String,
        device_type: String,
    }

    struct GpuContext {
        device: wgpu::Device,
        queue: wgpu::Queue,
        summary: AdapterSummary,
        /// Shared bind-group layout: binding 0 = uniform, 1 = storage(ro), 2 = storage(rw).
        bgl_u_ro_rw: wgpu::BindGroupLayout,
        /// Shared bind-group layout: binding 0 = uniform, 1 = storage(rw).
        bgl_u_rw: wgpu::BindGroupLayout,
        /// Shared bind-group layout: binding 0 = uniform, 1 = storage(rw), 2 = storage(rw).
        bgl_u_rw_rw: wgpu::BindGroupLayout,
        huygens_pipeline: wgpu::ComputePipeline,
        resample_pipeline: wgpu::ComputePipeline,
        fft2d_pipeline: wgpu::ComputePipeline,
        angular_spectrum_pipeline: wgpu::ComputePipeline,
        weighted_dft_pipeline: wgpu::ComputePipeline,
        /// Serializes compute submissions that share synchronous readback polling.
        dispatch_lock: Mutex<()>,
    }

    static GPU_CONTEXT: OnceLock<Result<GpuContext, String>> = OnceLock::new();

    fn device_type_rank(kind: wgpu::DeviceType) -> Option<u8> {
        match kind {
            wgpu::DeviceType::DiscreteGpu => Some(3),
            wgpu::DeviceType::IntegratedGpu => Some(2),
            wgpu::DeviceType::VirtualGpu => Some(1),
            // Reject software rasterizers (llvmpipe, Microsoft Basic Render Driver, etc.):
            // they are far slower than native multi-core f64 CPU execution.
            wgpu::DeviceType::Cpu | wgpu::DeviceType::Other => None,
        }
    }

    fn device_type_label(kind: wgpu::DeviceType) -> &'static str {
        match kind {
            wgpu::DeviceType::DiscreteGpu => "discrete",
            wgpu::DeviceType::IntegratedGpu => "integrated",
            wgpu::DeviceType::VirtualGpu => "virtual",
            wgpu::DeviceType::Cpu => "cpu",
            wgpu::DeviceType::Other => "other",
        }
    }

    fn storage_entry(binding: u32, read_only: bool) -> wgpu::BindGroupLayoutEntry {
        wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }
    }

    fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
        wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }
    }

    fn make_pipeline(
        device: &wgpu::Device,
        label: &str,
        wgsl: &str,
        bgl: &wgpu::BindGroupLayout,
    ) -> wgpu::ComputePipeline {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(wgsl.into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &[Some(bgl)],
            immediate_size: 0,
        });
        device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(label),
            layout: Some(&layout),
            module: &shader,
            entry_point: Some("main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        })
    }

    fn init_gpu_context() -> Result<GpuContext, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let mut adapters: Vec<wgpu::Adapter> =
            pollster::block_on(instance.enumerate_adapters(wgpu::Backends::PRIMARY));
        adapters.retain(|adapter| device_type_rank(adapter.get_info().device_type).is_some());
        adapters.sort_by_key(|adapter| {
            std::cmp::Reverse(device_type_rank(adapter.get_info().device_type).unwrap_or(0))
        });

        let adapter = if let Some(best) = adapters.into_iter().next() {
            best
        } else {
            let fallback =
                pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    compatible_surface: None,
                    force_fallback_adapter: false,
                    apply_limit_buckets: false,
                }))
                .map_err(|e| format!("No hardware GPU adapter found ({e})"))?;
            if device_type_rank(fallback.get_info().device_type).is_none() {
                return Err(format!(
                    "Only software adapter available ({})",
                    fallback.get_info().name
                ));
            }
            fallback
        };

        let info = adapter.get_info();
        let summary = AdapterSummary {
            name: info.name,
            backend: format!("{:?}", info.backend),
            device_type: device_type_label(info.device_type).to_string(),
        };

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("hissabeth-compute"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(|e| format!("Failed to initialize GPU device: {e}"))?;

        let bgl_u_ro_rw = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bgl-u-ro-rw"),
            entries: &[
                uniform_entry(0),
                storage_entry(1, true),
                storage_entry(2, false),
            ],
        });
        let bgl_u_rw = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bgl-u-rw"),
            entries: &[uniform_entry(0), storage_entry(1, false)],
        });
        let bgl_u_rw_rw = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bgl-u-rw-rw"),
            entries: &[
                uniform_entry(0),
                storage_entry(1, false),
                storage_entry(2, false),
            ],
        });

        let huygens_pipeline = make_pipeline(&device, "huygens-psf", HUYGENS_WGSL, &bgl_u_ro_rw);
        let resample_pipeline =
            make_pipeline(&device, "bench-resample", RESAMPLE_WGSL, &bgl_u_ro_rw);
        let fft2d_pipeline = make_pipeline(&device, "bench-fft2d", FFT2D_WGSL, &bgl_u_rw);
        let angular_spectrum_pipeline = make_pipeline(
            &device,
            "bench-angular-spectrum",
            ANGULAR_SPECTRUM_WGSL,
            &bgl_u_rw_rw,
        );
        let weighted_dft_pipeline =
            make_pipeline(&device, "weighted-dft-1d", WEIGHTED_DFT_WGSL, &bgl_u_ro_rw);

        Ok(GpuContext {
            device,
            queue,
            summary,
            bgl_u_ro_rw,
            bgl_u_rw,
            bgl_u_rw_rw,
            huygens_pipeline,
            resample_pipeline,
            fft2d_pipeline,
            angular_spectrum_pipeline,
            weighted_dft_pipeline,
            dispatch_lock: Mutex::new(()),
        })
    }

    fn gpu_context() -> Result<&'static GpuContext, &'static str> {
        GPU_CONTEXT
            .get_or_init(init_gpu_context)
            .as_ref()
            .map_err(|s| s.as_str())
    }

    /// Probes hardware GPU availability (cached after first call) and reports current policy.
    pub fn detect_device() -> ComputeDeviceInfo {
        let cpu_threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
            .clamp(1, 32);
        let configured = configured_backend();
        let env = env_override();
        let effective = env.as_ref().map(|(_, b)| *b).unwrap_or(configured);

        match gpu_context() {
            Ok(ctx) => ComputeDeviceInfo {
                available: true,
                name: Some(ctx.summary.name.clone()),
                backend: Some(ctx.summary.backend.clone()),
                device_type: Some(ctx.summary.device_type.clone()),
                cpu_threads,
                configured: configured.as_str(),
                effective: effective.as_str(),
                env_override: env.map(|(raw, _)| raw),
                reason: None,
            },
            Err(reason) => ComputeDeviceInfo {
                available: false,
                name: None,
                backend: None,
                device_type: None,
                cpu_threads,
                configured: configured.as_str(),
                effective: effective.as_str(),
                env_override: env.map(|(raw, _)| raw),
                reason: Some(reason.to_string()),
            },
        }
    }

    fn should_attempt_gpu(work_units: u64, auto_threshold: u64) -> bool {
        match effective_backend() {
            ComputeBackend::Cpu => false,
            ComputeBackend::Gpu => true,
            ComputeBackend::Auto => work_units >= auto_threshold,
        }
    }

    /// Fast zero-allocation pre-check so callers skip f64→f32 staging when CPU will be used.
    pub(crate) fn will_attempt_resample(batch: usize, in_len: usize, out_len: usize) -> bool {
        let work_units = (batch as u64)
            .saturating_mul(out_len as u64)
            .saturating_mul(in_len as u64);
        batch > 0
            && in_len > 0
            && out_len > 0
            && should_attempt_gpu(work_units, RESAMPLE_AUTO_THRESHOLD)
    }

    /// Fast zero-allocation pre-check for fused 2-D angular spectrum propagation.
    pub(crate) fn will_attempt_propagate(nx: usize, ny: usize) -> bool {
        (8..=256).contains(&nx)
            && (8..=256).contains(&ny)
            && nx.is_power_of_two()
            && ny.is_power_of_two()
            && should_attempt_gpu((nx * ny) as u64, PROPAGATE_AUTO_THRESHOLD)
    }

    fn readback_f32(
        ctx: &GpuContext,
        staging: &wgpu::Buffer,
        submission: wgpu::SubmissionIndex,
        count: usize,
    ) -> Result<Vec<f32>, String> {
        let slice = staging.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        ctx.device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: None,
            })
            .map_err(|e| format!("GPU poll failed: {e:?}"))?;
        rx.recv()
            .map_err(|_| "GPU readback channel closed".to_string())?
            .map_err(|e| format!("GPU buffer map failed: {e:?}"))?;

        let mapped = slice
            .get_mapped_range()
            .map_err(|e| format!("GPU mapped range failed: {e}"))?;
        let floats: &[f32] = bytemuck::cast_slice(&mapped);
        let mut out = Vec::with_capacity(count);
        for &v in floats.iter().take(count) {
            if !v.is_finite() {
                drop(mapped);
                staging.unmap();
                return Err("Non-finite GPU output".into());
            }
            out.push(v);
        }
        drop(mapped);
        staging.unmap();
        Ok(out)
    }

    fn make_uniform_buf<T: bytemuck::Pod>(
        ctx: &GpuContext,
        label: &str,
        value: &T,
    ) -> wgpu::Buffer {
        let buf = ctx.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: std::mem::size_of::<T>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        ctx.queue.write_buffer(&buf, 0, bytemuck::bytes_of(value));
        buf
    }

    fn make_storage_input<T: bytemuck::Pod>(
        ctx: &GpuContext,
        label: &str,
        data: &[T],
    ) -> wgpu::Buffer {
        let buf = ctx.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: std::mem::size_of_val(data) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        ctx.queue.write_buffer(&buf, 0, bytemuck::cast_slice(data));
        buf
    }

    fn make_output_and_staging(
        ctx: &GpuContext,
        label: &str,
        bytes: u64,
    ) -> (wgpu::Buffer, wgpu::Buffer) {
        let output = ctx.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: bytes,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let staging = ctx.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("staging"),
            size: bytes,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        (output, staging)
    }

    // ---------------------------------------------------------------------------
    // 1. Direct Huygens-Fresnel PSF
    // ---------------------------------------------------------------------------

    #[repr(C)]
    #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
    struct HuygensParams {
        size: u32,
        num_pupils: u32,
        _pad0: u32,
        _pad1: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
    struct HuygensPupil {
        kx: f32,
        ky: f32,
        base: f32,
        _pad: f32,
    }

    /// Minimum pupil × pixel evaluations before `Auto` dispatches Huygens PSF to GPU.
    const HUYGENS_AUTO_THRESHOLD: u64 = 2_000_000;
    /// Guard against f32 trig argument precision loss if a caller picks a huge custom pitch.
    const MAX_PHASE_SPAN_RAD: f64 = 1.0e4;

    /// Attempts to evaluate the unnormalized Huygens-Fresnel PSF intensity grid on GPU.
    pub(crate) fn try_huygens_psf_intensity(
        valid_pupils: &[(f64, f64, f64)],
        size: usize,
        pixel: f64,
        scale: f64,
    ) -> Option<Vec<f64>> {
        let work_units = (valid_pupils.len() as u64)
            .saturating_mul(size as u64)
            .saturating_mul(size as u64);
        if valid_pupils.is_empty()
            || size == 0
            || !should_attempt_gpu(work_units, HUYGENS_AUTO_THRESHOLD)
        {
            return None;
        }

        let half = (size / 2) as f64;
        let step = scale * pixel;
        let max_span = valid_pupils.iter().fold(0.0_f64, |acc, &(px, py, _)| {
            let span = (step * (px.abs() + py.abs())) * (size as f64);
            acc.max(span)
        });
        if !max_span.is_finite() || max_span > MAX_PHASE_SPAN_RAD {
            return None;
        }

        let ctx = gpu_context().ok()?;
        let gpu_pupils: Vec<HuygensPupil> = valid_pupils
            .iter()
            .map(|&(px, py, phase_opd)| {
                let kx = step * px;
                let ky = step * py;
                let base = (-half * (kx + ky) - phase_opd).rem_euclid(std::f64::consts::TAU);
                HuygensPupil {
                    kx: kx as f32,
                    ky: ky as f32,
                    base: base as f32,
                    _pad: 0.0,
                }
            })
            .collect();

        match dispatch_huygens(ctx, &gpu_pupils, size as u32) {
            Ok(out) => Some(out),
            Err(err) => {
                eprintln!("GPU Huygens PSF failed, falling back to CPU: {err}");
                None
            }
        }
    }

    fn dispatch_huygens(
        ctx: &GpuContext,
        pupils: &[HuygensPupil],
        size: u32,
    ) -> Result<Vec<f64>, String> {
        let _guard = ctx
            .dispatch_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let pixel_count = (size as usize)
            .checked_mul(size as usize)
            .ok_or("Huygens PSF size overflow")?;
        let output_bytes = (pixel_count * std::mem::size_of::<f32>()) as u64;

        let params = HuygensParams {
            size,
            num_pupils: u32::try_from(pupils.len()).map_err(|_| "Too many pupil samples")?,
            _pad0: 0,
            _pad1: 0,
        };

        let params_buf = make_uniform_buf(ctx, "huygens-params", &params);
        let pupils_buf = make_storage_input(ctx, "huygens-pupils", pupils);
        let (output_buf, staging_buf) =
            make_output_and_staging(ctx, "huygens-output", output_bytes);

        let bind_group = ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("huygens-bg"),
            layout: &ctx.bgl_u_ro_rw,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: params_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: pupils_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: output_buf.as_entire_binding(),
                },
            ],
        });

        let mut encoder = ctx
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("huygens-encoder"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("huygens-pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&ctx.huygens_pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            let groups = size.div_ceil(8);
            pass.dispatch_workgroups(groups, groups, 1);
        }
        encoder.copy_buffer_to_buffer(&output_buf, 0, &staging_buf, 0, output_bytes);
        let submission = ctx.queue.submit(Some(encoder.finish()));

        let floats = readback_f32(ctx, &staging_buf, submission, pixel_count)?;
        Ok(floats.into_iter().map(|v| v as f64).collect())
    }

    // ---------------------------------------------------------------------------
    // 2. Batched 1-D Trigonometric Field Resampling (bench_field::resample)
    // ---------------------------------------------------------------------------

    #[repr(C)]
    #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
    struct ResampleParams {
        batch: u32,
        in_len: u32,
        out_len: u32,
        pos_scale: f32,
        p0: f32,
        pb: f32,
        pj: f32,
        min_pos: f32,
        max_pos: f32,
        _pad0: f32,
        _pad1: f32,
        _pad2: f32,
    }

    /// Minimum batch × out_len × in_len complex FMAs before `Auto` uses GPU for resampling.
    const RESAMPLE_AUTO_THRESHOLD: u64 = 1_000_000;

    /// Evaluates a batched 1-D band-limited trigonometric interpolation pass on GPU.
    /// `spectra` holds `batch * in_len` interleaved `[re, im]` forward-FFT bins.
    /// For each `(b, j)`, raw position is `p0 + pb * b + pj * j`, checked against `[min_pos, max_pos]`,
    /// and evaluated at `raw_pos * pos_scale`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_trigonometric_resample_pass(
        spectra: &[[f32; 2]],
        batch: usize,
        in_len: usize,
        out_len: usize,
        pos_scale: f64,
        p0: f64,
        pb: f64,
        pj: f64,
        min_pos: f64,
        max_pos: f64,
    ) -> Option<Vec<[f64; 2]>> {
        let work_units = (batch as u64)
            .saturating_mul(out_len as u64)
            .saturating_mul(in_len as u64);
        if batch == 0
            || in_len == 0
            || out_len == 0
            || spectra.len() != batch * in_len
            || !should_attempt_gpu(work_units, RESAMPLE_AUTO_THRESHOLD)
        {
            return None;
        }

        let ctx = gpu_context().ok()?;
        let params = ResampleParams {
            batch: u32::try_from(batch).ok()?,
            in_len: u32::try_from(in_len).ok()?,
            out_len: u32::try_from(out_len).ok()?,
            pos_scale: pos_scale as f32,
            p0: p0 as f32,
            pb: pb as f32,
            pj: pj as f32,
            min_pos: min_pos as f32,
            max_pos: max_pos as f32,
            _pad0: 0.0,
            _pad1: 0.0,
            _pad2: 0.0,
        };

        match dispatch_resample(ctx, spectra, &params) {
            Ok(out) => Some(out),
            Err(err) => {
                eprintln!("GPU field resample failed, falling back to CPU: {err}");
                None
            }
        }
    }

    fn dispatch_resample(
        ctx: &GpuContext,
        spectra: &[[f32; 2]],
        params: &ResampleParams,
    ) -> Result<Vec<[f64; 2]>, String> {
        let _guard = ctx
            .dispatch_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let out_count = (params.batch as usize)
            .checked_mul(params.out_len as usize)
            .ok_or("Resample output size overflow")?;
        let out_floats = out_count * 2;
        let out_bytes = (out_floats * std::mem::size_of::<f32>()) as u64;

        let params_buf = make_uniform_buf(ctx, "resample-params", params);
        let spectra_buf = make_storage_input(ctx, "resample-spectra", spectra);
        let (output_buf, staging_buf) = make_output_and_staging(ctx, "resample-output", out_bytes);

        let bind_group = ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("resample-bg"),
            layout: &ctx.bgl_u_ro_rw,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: params_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: spectra_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: output_buf.as_entire_binding(),
                },
            ],
        });

        let mut encoder = ctx
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("resample-encoder"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("resample-pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&ctx.resample_pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            pass.dispatch_workgroups(params.out_len.div_ceil(64), params.batch, 1);
        }
        encoder.copy_buffer_to_buffer(&output_buf, 0, &staging_buf, 0, out_bytes);
        let submission = ctx.queue.submit(Some(encoder.finish()));

        let raw = readback_f32(ctx, &staging_buf, submission, out_floats)?;
        let mut out = Vec::with_capacity(out_count);
        for pair in raw.as_chunks::<2>().0 {
            out.push([pair[0] as f64, pair[1] as f64]);
        }
        Ok(out)
    }

    // ---------------------------------------------------------------------------
    // 3. Fused 2-D Band-Limited Angular Spectrum Propagation (bench_field::propagate)
    // ---------------------------------------------------------------------------

    #[repr(C)]
    #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
    struct FftParams {
        nx: u32,
        ny: u32,
        axis: u32,
        inverse: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
    struct PropParams {
        nx: u32,
        ny: u32,
        _pad0: u32,
        _pad1: u32,
        inv_nx_pitch: f32,
        inv_ny_pitch: f32,
        limit_x: f32,
        limit_y: f32,
        to_phys_00: f32,
        to_phys_01: f32,
        to_phys_10: f32,
        to_phys_11: f32,
        k: f32,
        length: f32,
        _pad2: f32,
        _pad3: f32,
    }

    /// Minimum grid cells before `Auto` dispatches fused 2-D angular spectrum propagation to GPU.
    /// At 128×128 (16,384 cells), 5 fused GPU passes avoid intermediate CPU transfers.
    const PROPAGATE_AUTO_THRESHOLD: u64 = 16_384;

    /// Runs forward 2D FFT → band-limited angular-spectrum transfer → inverse 2D FFT in one GPU submit.
    /// Returns `Some((propagated_field, kept_energy, dropped_energy))` on success.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_propagate_angular_spectrum(
        field: &[[f32; 2]],
        nx: usize,
        ny: usize,
        pitch: f64,
        to_physical: [[f64; 2]; 2],
        limit: [f64; 2],
        length: f64,
        wavelength: f64,
    ) -> Option<(Vec<[f64; 2]>, f64, f64)> {
        let total = nx.checked_mul(ny)?;
        if !(8..=256).contains(&nx)
            || !(8..=256).contains(&ny)
            || !nx.is_power_of_two()
            || !ny.is_power_of_two()
            || field.len() != total
            || !should_attempt_gpu(total as u64, PROPAGATE_AUTO_THRESHOLD)
        {
            return None;
        }

        // Guard f32 phase precision for extreme propagation distances.
        let k = 1.0 / wavelength;
        let f_max_x = limit[0].min(0.5 / pitch);
        let f_max_y = limit[1].min(0.5 / pitch);
        let phys_max = (to_physical[0][0].abs() * f_max_x + to_physical[0][1].abs() * f_max_y)
            .hypot(to_physical[1][0].abs() * f_max_x + to_physical[1][1].abs() * f_max_y)
            .min(k);
        let max_phase = std::f64::consts::TAU * length.abs() * phys_max * phys_max / k;
        if !max_phase.is_finite() || max_phase > MAX_PHASE_SPAN_RAD {
            return None;
        }

        let ctx = gpu_context().ok()?;
        let prop_params = PropParams {
            nx: nx as u32,
            ny: ny as u32,
            _pad0: 0,
            _pad1: 0,
            inv_nx_pitch: (1.0 / (nx as f64 * pitch)) as f32,
            inv_ny_pitch: (1.0 / (ny as f64 * pitch)) as f32,
            limit_x: limit[0] as f32,
            limit_y: limit[1] as f32,
            to_phys_00: to_physical[0][0] as f32,
            to_phys_01: to_physical[0][1] as f32,
            to_phys_10: to_physical[1][0] as f32,
            to_phys_11: to_physical[1][1] as f32,
            k: k as f32,
            length: length as f32,
            _pad2: 0.0,
            _pad3: 0.0,
        };

        match dispatch_propagate(ctx, field, &prop_params) {
            Ok(res) => Some(res),
            Err(err) => {
                eprintln!("GPU angular-spectrum propagation failed, falling back to CPU: {err}");
                None
            }
        }
    }

    fn dispatch_propagate(
        ctx: &GpuContext,
        field: &[[f32; 2]],
        prop_params: &PropParams,
    ) -> Result<(Vec<[f64; 2]>, f64, f64), String> {
        let _guard = ctx
            .dispatch_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let total = (prop_params.nx as usize) * (prop_params.ny as usize);
        let field_floats = total * 2;
        let field_bytes = (field_floats * std::mem::size_of::<f32>()) as u64;

        let data_buf = ctx.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("prop-data"),
            size: field_bytes,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST
                | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        ctx.queue
            .write_buffer(&data_buf, 0, bytemuck::cast_slice(field));

        let data_staging = ctx.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("prop-data-staging"),
            size: field_bytes,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let energy_groups = (total as u32).div_ceil(256);
        let energy_floats = (energy_groups as usize) * 2;
        let energy_bytes = (energy_floats * std::mem::size_of::<f32>()) as u64;
        let (energy_buf, energy_staging) =
            make_output_and_staging(ctx, "prop-energy", energy_bytes);

        let make_fft_bg = |axis: u32, inverse: u32| {
            let u = make_uniform_buf(
                ctx,
                "fft-params",
                &FftParams {
                    nx: prop_params.nx,
                    ny: prop_params.ny,
                    axis,
                    inverse,
                },
            );
            ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("fft-bg"),
                layout: &ctx.bgl_u_rw,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: u.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: data_buf.as_entire_binding(),
                    },
                ],
            })
        };

        let bg_fwd_row = make_fft_bg(0, 0);
        let bg_fwd_col = make_fft_bg(1, 0);
        let bg_inv_row = make_fft_bg(0, 1);
        let bg_inv_col = make_fft_bg(1, 1);

        let prop_u = make_uniform_buf(ctx, "prop-params", prop_params);
        let bg_prop = ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("prop-bg"),
            layout: &ctx.bgl_u_rw_rw,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: prop_u.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: data_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: energy_buf.as_entire_binding(),
                },
            ],
        });

        let mut encoder = ctx
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("prop-encoder"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("prop-pass"),
                timestamp_writes: None,
            });
            // 1. Forward 2D FFT (rows then cols)
            pass.set_pipeline(&ctx.fft2d_pipeline);
            pass.set_bind_group(0, &bg_fwd_row, &[]);
            pass.dispatch_workgroups(prop_params.ny, 1, 1);

            pass.set_bind_group(0, &bg_fwd_col, &[]);
            pass.dispatch_workgroups(prop_params.nx, 1, 1);

            // 2. Angular-spectrum transfer + band-limit mask + energy stats
            pass.set_pipeline(&ctx.angular_spectrum_pipeline);
            pass.set_bind_group(0, &bg_prop, &[]);
            pass.dispatch_workgroups(energy_groups, 1, 1);

            // 3. Inverse 2D FFT (rows then cols)
            pass.set_pipeline(&ctx.fft2d_pipeline);
            pass.set_bind_group(0, &bg_inv_row, &[]);
            pass.dispatch_workgroups(prop_params.ny, 1, 1);

            pass.set_bind_group(0, &bg_inv_col, &[]);
            pass.dispatch_workgroups(prop_params.nx, 1, 1);
        }
        encoder.copy_buffer_to_buffer(&data_buf, 0, &data_staging, 0, field_bytes);
        encoder.copy_buffer_to_buffer(&energy_buf, 0, &energy_staging, 0, energy_bytes);
        let submission = ctx.queue.submit(Some(encoder.finish()));

        // Map both staging buffers concurrently before polling once.
        let data_slice = data_staging.slice(..);
        let energy_slice = energy_staging.slice(..);
        let (tx_d, rx_d) = std::sync::mpsc::channel();
        let (tx_e, rx_e) = std::sync::mpsc::channel();
        data_slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx_d.send(res);
        });
        energy_slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx_e.send(res);
        });
        ctx.device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: None,
            })
            .map_err(|e| format!("GPU poll failed: {e:?}"))?;
        rx_d.recv()
            .map_err(|_| "GPU data readback channel closed".to_string())?
            .map_err(|e| format!("GPU data map failed: {e:?}"))?;
        rx_e.recv()
            .map_err(|_| "GPU energy readback channel closed".to_string())?
            .map_err(|e| format!("GPU energy map failed: {e:?}"))?;

        let data_view = data_slice
            .get_mapped_range()
            .map_err(|e| format!("GPU data view failed: {e}"))?;
        let data_f32: &[f32] = bytemuck::cast_slice(&data_view);
        let mut out = Vec::with_capacity(total);
        for pair in data_f32.as_chunks::<2>().0.iter().take(total) {
            if !pair[0].is_finite() || !pair[1].is_finite() {
                drop(data_view);
                data_staging.unmap();
                energy_staging.unmap();
                return Err("Non-finite GPU field output".into());
            }
            out.push([pair[0] as f64, pair[1] as f64]);
        }
        drop(data_view);
        data_staging.unmap();

        let energy_view = energy_slice
            .get_mapped_range()
            .map_err(|e| format!("GPU energy view failed: {e}"))?;
        let energy_f32: &[f32] = bytemuck::cast_slice(&energy_view);
        let (mut kept, mut dropped) = (0.0_f64, 0.0_f64);
        for pair in energy_f32
            .as_chunks::<2>()
            .0
            .iter()
            .take(energy_groups as usize)
        {
            if !pair[0].is_finite() || !pair[1].is_finite() {
                drop(energy_view);
                energy_staging.unmap();
                return Err("Non-finite GPU energy output".into());
            }
            kept += pair[0] as f64;
            dropped += pair[1] as f64;
        }
        drop(energy_view);
        energy_staging.unmap();

        Ok((out, kept, dropped))
    }

    // ---------------------------------------------------------------------------
    // 4. Uniform-Frequency 1-D Weighted DFT (Geometric MTF & Skew OTF Cut)
    // ---------------------------------------------------------------------------

    #[repr(C)]
    #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
    struct DftParams {
        num_samples: u32,
        num_freqs: u32,
        _pad0: u32,
        _pad1: u32,
    }

    /// Minimum sample × frequency trig evaluations before `Auto` dispatches 1-D weighted DFT to GPU.
    const WEIGHTED_DFT_AUTO_THRESHOLD: u64 = 1_000_000;

    /// Computes `out[f] = Σ weight_i * exp(-i * f * TAU * step * pos_i)` for `f in 0..num_freqs`.
    /// Pre-reduces `TAU * step * pos_i` modulo `2π` in f64 before uploading to f32 GPU storage.
    pub(crate) fn try_weighted_dft_1d(
        samples: &[(f64, f64)],
        step: f64,
        num_freqs: usize,
    ) -> Option<Vec<[f64; 2]>> {
        let work_units = (samples.len() as u64).saturating_mul(num_freqs as u64);
        if samples.is_empty()
            || num_freqs == 0
            || !step.is_finite()
            || !should_attempt_gpu(work_units, WEIGHTED_DFT_AUTO_THRESHOLD)
        {
            return None;
        }

        // Because angle_step is reduced to [0, 2π), max angle is num_freqs * 2π.
        if (num_freqs as f64) * std::f64::consts::TAU > MAX_PHASE_SPAN_RAD {
            return None;
        }

        let ctx = gpu_context().ok()?;
        let gpu_samples: Vec<[f32; 2]> = samples
            .iter()
            .map(|&(pos, weight)| {
                let angle_step =
                    (std::f64::consts::TAU * step * pos).rem_euclid(std::f64::consts::TAU);
                [angle_step as f32, weight as f32]
            })
            .collect();

        match dispatch_weighted_dft(ctx, &gpu_samples, num_freqs as u32) {
            Ok(out) => Some(out),
            Err(err) => {
                eprintln!("GPU weighted DFT failed, falling back to CPU: {err}");
                None
            }
        }
    }

    fn dispatch_weighted_dft(
        ctx: &GpuContext,
        samples: &[[f32; 2]],
        num_freqs: u32,
    ) -> Result<Vec<[f64; 2]>, String> {
        let _guard = ctx
            .dispatch_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let out_floats = (num_freqs as usize) * 2;
        let out_bytes = (out_floats * std::mem::size_of::<f32>()) as u64;

        let params = DftParams {
            num_samples: u32::try_from(samples.len()).map_err(|_| "Too many DFT samples")?,
            num_freqs,
            _pad0: 0,
            _pad1: 0,
        };

        let params_buf = make_uniform_buf(ctx, "dft-params", &params);
        let samples_buf = make_storage_input(ctx, "dft-samples", samples);
        let (output_buf, staging_buf) = make_output_and_staging(ctx, "dft-output", out_bytes);

        let bind_group = ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dft-bg"),
            layout: &ctx.bgl_u_ro_rw,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: params_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: samples_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: output_buf.as_entire_binding(),
                },
            ],
        });

        let mut encoder = ctx
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dft-encoder"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dft-pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&ctx.weighted_dft_pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            pass.dispatch_workgroups(num_freqs, 1, 1);
        }
        encoder.copy_buffer_to_buffer(&output_buf, 0, &staging_buf, 0, out_bytes);
        let submission = ctx.queue.submit(Some(encoder.finish()));

        let raw = readback_f32(ctx, &staging_buf, submission, out_floats)?;
        let mut out = Vec::with_capacity(num_freqs as usize);
        for pair in raw.as_chunks::<2>().0 {
            out.push([pair[0] as f64, pair[1] as f64]);
        }
        Ok(out)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn backend_parse_roundtrips() {
            for (input, expected) in [
                ("auto", ComputeBackend::Auto),
                ("AUTO", ComputeBackend::Auto),
                ("gpu", ComputeBackend::Gpu),
                ("cpu", ComputeBackend::Cpu),
            ] {
                assert_eq!(ComputeBackend::parse(input), Some(expected));
                assert_eq!(expected.as_str(), input.to_ascii_lowercase());
            }
            assert_eq!(ComputeBackend::parse("invalid"), None);
        }

        #[test]
        fn gpu_huygens_matches_cpu_reference_when_available() {
            let Ok(ctx) = gpu_context() else {
                let info = detect_device();
                assert!(!info.available);
                assert!(info.reason.is_some());
                return;
            };

            let size = 33usize;
            let pixel = 0.002;
            let scale = 1200.0;
            let half = (size / 2) as f64;
            let valid_pupils: Vec<(f64, f64, f64)> = (0..256)
                .map(|k| {
                    let a = (k as f64) * 0.13;
                    let r = ((k as f64) / 256.0).sqrt() * 5.0;
                    (r * a.cos(), r * a.sin(), (k as f64) * 0.07)
                })
                .collect();

            let mut cpu = Vec::with_capacity(size * size);
            for i in 0..size {
                let y = (i as f64 - half) * pixel;
                for j in 0..size {
                    let x = (j as f64 - half) * pixel;
                    let (mut re, mut im) = (0.0_f64, 0.0_f64);
                    for &(px, py, phase_opd) in &valid_pupils {
                        let (sin, cos) = (scale * (y * py + x * px) - phase_opd).sin_cos();
                        re += cos;
                        im -= sin;
                    }
                    cpu.push(re * re + im * im);
                }
            }

            let step = scale * pixel;
            let gpu_pupils: Vec<HuygensPupil> = valid_pupils
                .iter()
                .map(|&(px, py, phase_opd)| {
                    let kx = step * px;
                    let ky = step * py;
                    let base = (-half * (kx + ky) - phase_opd).rem_euclid(std::f64::consts::TAU);
                    HuygensPupil {
                        kx: kx as f32,
                        ky: ky as f32,
                        base: base as f32,
                        _pad: 0.0,
                    }
                })
                .collect();
            let gpu = dispatch_huygens(ctx, &gpu_pupils, size as u32).unwrap();
            let peak = cpu.iter().copied().fold(0.0_f64, f64::max).max(1.0);
            let max_rel = cpu
                .iter()
                .zip(&gpu)
                .map(|(a, b)| (a - b).abs() / peak)
                .fold(0.0_f64, f64::max);
            assert!(max_rel < 1e-4, "GPU Huygens max relative error {max_rel}");
        }

        #[test]
        fn gpu_weighted_dft_matches_cpu_reference_when_available() {
            let Ok(ctx) = gpu_context() else {
                return;
            };
            let num_freqs = 65usize;
            let step = 1.5;
            let samples: Vec<(f64, f64)> = (0..1024)
                .map(|i| {
                    let pos = (i as f64 - 512.0) * 0.003;
                    let w = 1.0 / 1024.0;
                    (pos, w)
                })
                .collect();
            let gpu_samples: Vec<[f32; 2]> = samples
                .iter()
                .map(|&(pos, w)| {
                    let a = (std::f64::consts::TAU * step * pos).rem_euclid(std::f64::consts::TAU);
                    [a as f32, w as f32]
                })
                .collect();
            let gpu = dispatch_weighted_dft(ctx, &gpu_samples, num_freqs as u32).unwrap();
            assert_eq!(gpu.len(), num_freqs);
            for (f, bin) in gpu.iter().enumerate() {
                let (mut re, mut im) = (0.0_f64, 0.0_f64);
                for &(pos, w) in &samples {
                    let (s, c) = (std::f64::consts::TAU * (f as f64 * step) * pos).sin_cos();
                    re += w * c;
                    im -= w * s;
                }
                assert!((bin[0] - re).abs() < 1e-4);
                assert!((bin[1] - im).abs() < 1e-4);
            }
        }

        #[test]
        fn gpu_resample_and_propagate_compile_and_match_cpu_when_available() {
            let Ok(ctx) = gpu_context() else {
                return;
            };
            // Resample smoke check (batch=4, in_len=16, out_len=16)
            let batch = 4usize;
            let in_len = 16usize;
            let out_len = 16usize;
            let spectra: Vec<[f32; 2]> = (0..batch * in_len)
                .map(|i| [((i % 7) as f32) * 0.1, ((i % 5) as f32) * -0.05])
                .collect();
            let params = ResampleParams {
                batch: batch as u32,
                in_len: in_len as u32,
                out_len: out_len as u32,
                pos_scale: 1.0,
                p0: 0.25,
                pb: 0.1,
                pj: 0.9,
                min_pos: -0.5,
                max_pos: (in_len as f32) - 0.5,
                _pad0: 0.0,
                _pad1: 0.0,
                _pad2: 0.0,
            };
            let gpu = dispatch_resample(ctx, &spectra, &params).unwrap();
            assert_eq!(gpu.len(), batch * out_len);
            // Verify first element against direct CPU trigonometric sum
            let pos = 0.25_f64;
            let half = in_len / 2;
            let (mut re, mut im) = (0.0_f64, 0.0_f64);
            for (bin, v) in spectra.iter().take(in_len).enumerate() {
                let freq = if bin < half {
                    bin as f64
                } else {
                    bin as f64 - in_len as f64
                };
                let (s, c) = (std::f64::consts::TAU * pos * freq / in_len as f64).sin_cos();
                re += v[0] as f64 * c - v[1] as f64 * s;
                im += v[0] as f64 * s + v[1] as f64 * c;
            }
            re /= in_len as f64;
            im /= in_len as f64;
            assert!((gpu[0][0] - re).abs() < 1e-5);
            assert!((gpu[0][1] - im).abs() < 1e-5);

            // Propagate zero-distance identity roundtrip check (16×16)
            let field: Vec<[f32; 2]> = (0..256)
                .map(|i| {
                    let x = (i % 16) as f32 - 8.0;
                    let y = (i / 16) as f32 - 8.0;
                    let g = (-(x * x + y * y) / 10.0).exp();
                    [g, 0.0]
                })
                .collect();
            let prop = PropParams {
                nx: 16,
                ny: 16,
                _pad0: 0,
                _pad1: 0,
                inv_nx_pitch: 1.0 / 16.0,
                inv_ny_pitch: 1.0 / 16.0,
                limit_x: 100.0,
                limit_y: 100.0,
                to_phys_00: 1.0,
                to_phys_01: 0.0,
                to_phys_10: 0.0,
                to_phys_11: 1.0,
                k: 1000.0,
                length: 0.0,
                _pad2: 0.0,
                _pad3: 0.0,
            };
            let (out, kept, dropped) = dispatch_propagate(ctx, &field, &prop).unwrap();
            assert_eq!(dropped, 0.0);
            assert!(kept > 0.0);
            for (a, b) in field.iter().zip(&out) {
                assert!((a[0] as f64 - b[0]).abs() < 1e-4);
                assert!((a[1] as f64 - b[1]).abs() < 1e-4);
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native_gpu::detect_device;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use native_gpu::{
    try_huygens_psf_intensity, try_propagate_angular_spectrum, try_trigonometric_resample_pass,
    try_weighted_dft_1d, will_attempt_propagate, will_attempt_resample,
};
