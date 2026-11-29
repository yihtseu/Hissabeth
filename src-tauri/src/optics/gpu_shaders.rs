// SPDX-License-Identifier: GPL-3.0-or-later
// WGSL compute shaders for dense, branch-free optical workloads.

pub(super) const HUYGENS_WGSL: &str = r#"
struct Params {
    size: u32,
    num_pupils: u32,
    _pad0: u32,
    _pad1: u32,
}

struct PupilSample {
    kx: f32,
    ky: f32,
    base: f32,
    _pad: f32,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> pupils: array<PupilSample>;
@group(0) @binding(2) var<storage, read_write> intensity: array<f32>;

var<workgroup> tile: array<PupilSample, 64>;

@compute @workgroup_size(8, 8, 1)
fn main(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(local_invocation_index) lid: u32,
) {
    let col = gid.x;
    let row = gid.y;
    let in_bounds = col < params.size && row < params.size;
    let x = f32(col);
    let y = f32(row);

    var re: f32 = 0.0;
    var im: f32 = 0.0;

    var base_idx: u32 = 0u;
    loop {
        if (base_idx >= params.num_pupils) {
            break;
        }
        let load_idx = base_idx + lid;
        if (load_idx < params.num_pupils) {
            tile[lid] = pupils[load_idx];
        }
        workgroupBarrier();

        if (in_bounds) {
            let count = min(64u, params.num_pupils - base_idx);
            for (var k: u32 = 0u; k < count; k = k + 1u) {
                let p = tile[k];
                let angle = p.base + x * p.kx + y * p.ky;
                re = re + cos(angle);
                im = im - sin(angle);
            }
        }
        workgroupBarrier();
        base_idx = base_idx + 64u;
    }

    if (in_bounds) {
        intensity[row * params.size + col] = re * re + im * im;
    }
}
"#;

/// Batched 1-D trigonometric interpolation from forward FFT spectra.
/// Each workgroup processes 64 output samples of one batch line, tiling the shared spectrum.
pub(super) const RESAMPLE_WGSL: &str = r#"
const TAU: f32 = 6.283185307179586;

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

@group(0) @binding(0) var<uniform> params: ResampleParams;
@group(0) @binding(1) var<storage, read> spectra: array<vec2<f32>>;
@group(0) @binding(2) var<storage, read_write> output: array<vec2<f32>>;

var<workgroup> tile: array<vec2<f32>, 64>;

@compute @workgroup_size(64, 1, 1)
fn main(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(local_invocation_index) lid: u32,
) {
    let j = gid.x;
    let b = gid.y;
    if (b >= params.batch) {
        return;
    }

    let in_bounds = j < params.out_len;
    let raw_pos = params.p0 + params.pb * f32(b) + params.pj * f32(j);
    let inside = in_bounds && raw_pos >= params.min_pos && raw_pos <= params.max_pos;
    let scaled_pos = raw_pos * params.pos_scale;
    let half_len = params.in_len >> 1u;
    let step = TAU * scaled_pos / f32(params.in_len);
    let spec_offset = b * params.in_len;

    var sum = vec2<f32>(0.0, 0.0);

    var base_bin: u32 = 0u;
    loop {
        if (base_bin >= params.in_len) {
            break;
        }
        let load_bin = base_bin + lid;
        if (load_bin < params.in_len) {
            tile[lid] = spectra[spec_offset + load_bin];
        }
        workgroupBarrier();

        if (inside) {
            let count = min(64u, params.in_len - base_bin);
            for (var t: u32 = 0u; t < count; t = t + 1u) {
                let bin = base_bin + t;
                let freq = select(f32(i32(bin) - i32(params.in_len)), f32(bin), bin < half_len);
                let angle = step * freq;
                let c = cos(angle);
                let s = sin(angle);
                let v = tile[t];
                sum = sum + vec2<f32>(v.x * c - v.y * s, v.x * s + v.y * c);
            }
        }
        workgroupBarrier();
        base_bin = base_bin + 64u;
    }

    if (in_bounds) {
        if (inside) {
            output[b * params.out_len + j] = sum * (1.0 / f32(params.in_len));
        } else {
            output[b * params.out_len + j] = vec2<f32>(0.0, 0.0);
        }
    }
}
"#;

/// Shared-memory radix-2 1-D FFT pass along rows (axis=0) or columns (axis=1) for n in 8..=256.
pub(super) const FFT2D_WGSL: &str = r#"
const TAU: f32 = 6.283185307179586;

struct FftParams {
    nx: u32,
    ny: u32,
    axis: u32,
    inverse: u32,
}

@group(0) @binding(0) var<uniform> params: FftParams;
@group(0) @binding(1) var<storage, read_write> data: array<vec2<f32>>;

var<workgroup> smem: array<vec2<f32>, 256>;

fn bit_reverse(x: u32, bits: u32) -> u32 {
    return reverseBits(x) >> (32u - bits);
}

@compute @workgroup_size(128, 1, 1)
fn main(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(local_invocation_index) lid: u32,
) {
    let line = wid.x;
    let is_col = params.axis != 0u;
    let n = select(params.nx, params.ny, is_col);
    let log2_n = countTrailingZeros(n);

    // Load line into bit-reversed shared memory (up to 2 elements per thread for n <= 256).
    for (var idx: u32 = lid; idx < n; idx = idx + 128u) {
        let rev = bit_reverse(idx, log2_n);
        let mem_idx = select(line * params.nx + idx, idx * params.nx + line, is_col);
        smem[rev] = data[mem_idx];
    }
    workgroupBarrier();

    let sign = select(-1.0, 1.0, params.inverse != 0u);
    let half_n = n >> 1u;
    var len: u32 = 2u;
    loop {
        if (len > n) {
            break;
        }
        let half = len >> 1u;
        if (lid < half_n) {
            let group = lid / half;
            let k = lid - group * half;
            let i0 = group * len + k;
            let i1 = i0 + half;
            let angle = sign * TAU * f32(k) / f32(len);
            let c = cos(angle);
            let s = sin(angle);
            let u = smem[i0];
            let v_raw = smem[i1];
            let v = vec2<f32>(v_raw.x * c - v_raw.y * s, v_raw.x * s + v_raw.y * c);
            smem[i0] = u + v;
            smem[i1] = u - v;
        }
        workgroupBarrier();
        len = len << 1u;
    }

    let scale = select(1.0, 1.0 / f32(n), params.inverse != 0u);
    for (var idx: u32 = lid; idx < n; idx = idx + 128u) {
        let mem_idx = select(line * params.nx + idx, idx * params.nx + line, is_col);
        data[mem_idx] = smem[idx] * scale;
    }
}
"#;

/// Band-limited angular-spectrum transfer function + per-workgroup kept/dropped energy reduction.
pub(super) const ANGULAR_SPECTRUM_WGSL: &str = r#"
const TAU: f32 = 6.283185307179586;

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

@group(0) @binding(0) var<uniform> params: PropParams;
@group(0) @binding(1) var<storage, read_write> data: array<vec2<f32>>;
@group(0) @binding(2) var<storage, read_write> energy: array<vec2<f32>>;

var<workgroup> smem_energy: array<vec2<f32>, 256>;

@compute @workgroup_size(256, 1, 1)
fn main(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(local_invocation_index) lid: u32,
) {
    let total = params.nx * params.ny;
    let i = gid.x;
    var e = vec2<f32>(0.0, 0.0); // (kept, dropped)

    if (i < total) {
        let ix = i % params.nx;
        let iy = i / params.nx;
        let sx = select(f32(i32(ix) - i32(params.nx)), f32(ix), ix < (params.nx >> 1u));
        let sy = select(f32(i32(iy) - i32(params.ny)), f32(iy), iy < (params.ny >> 1u));
        let fx = sx * params.inv_nx_pitch;
        let fy = sy * params.inv_ny_pitch;
        let px = params.to_phys_00 * fx + params.to_phys_01 * fy;
        let py = params.to_phys_10 * fx + params.to_phys_11 * fy;
        let f2 = px * px + py * py;
        let kz2 = params.k * params.k - f2;
        let v = data[i];
        let norm2 = v.x * v.x + v.y * v.y;

        if (kz2 <= 0.0 || abs(fx) > params.limit_x || abs(fy) > params.limit_y) {
            e.y = norm2;
            data[i] = vec2<f32>(0.0, 0.0);
        } else {
            e.x = norm2;
            let phase = -TAU * params.length * f2 / (sqrt(kz2) + params.k);
            let c = cos(phase);
            let s = sin(phase);
            data[i] = vec2<f32>(v.x * c - v.y * s, v.x * s + v.y * c);
        }
    }

    smem_energy[lid] = e;
    workgroupBarrier();

    var stride: u32 = 128u;
    loop {
        if (stride == 0u) {
            break;
        }
        if (lid < stride) {
            smem_energy[lid] = smem_energy[lid] + smem_energy[lid + stride];
        }
        workgroupBarrier();
        stride = stride >> 1u;
    }

    if (lid == 0u) {
        energy[wid.x] = smem_energy[0];
    }
}
"#;

/// Uniform-frequency 1-D weighted DFT reduction:
/// out[f] = Σ weight_i * exp(-i * f * angle_step_i) for f in 0..num_freqs.
pub(super) const WEIGHTED_DFT_WGSL: &str = r#"
struct DftParams {
    num_samples: u32,
    num_freqs: u32,
    _pad0: u32,
    _pad1: u32,
}

@group(0) @binding(0) var<uniform> params: DftParams;
@group(0) @binding(1) var<storage, read> samples: array<vec2<f32>>;
@group(0) @binding(2) var<storage, read_write> output: array<vec2<f32>>;

var<workgroup> smem: array<vec2<f32>, 256>;

@compute @workgroup_size(256, 1, 1)
fn main(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(local_invocation_index) lid: u32,
) {
    let freq_idx = wid.x;
    if (freq_idx >= params.num_freqs) {
        return;
    }
    let f = f32(freq_idx);
    var re: f32 = 0.0;
    var im: f32 = 0.0;

    for (var i: u32 = lid; i < params.num_samples; i = i + 256u) {
        let s = samples[i];
        let angle = f * s.x;
        re = re + s.y * cos(angle);
        im = im - s.y * sin(angle);
    }

    smem[lid] = vec2<f32>(re, im);
    workgroupBarrier();

    var stride: u32 = 128u;
    loop {
        if (stride == 0u) {
            break;
        }
        if (lid < stride) {
            smem[lid] = smem[lid] + smem[lid + stride];
        }
        workgroupBarrier();
        stride = stride >> 1u;
    }

    if (lid == 0u) {
        output[freq_idx] = smem[0];
    }
}
"#;
