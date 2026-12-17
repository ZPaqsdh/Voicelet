//! WGSL compute shaders for the native Qwen3-ASR GPU engine (DX12 only).

pub const GEMM_U8: &str = r#"
struct GemmParams {
    n: u32,
    k: u32,
    k_words: u32,
    batch: u32,
    w_off: u32,
    row_off: u32,
    q_off: u32,
    x_row0: u32,
    y_off: u32,
    y_stride: u32,
    accumulate: u32,
    bias_mode: u32,
    aux_off: u32,
    _p0: u32,
    _p1: u32,
    _p2: u32,
};

@group(0) @binding(0) var<storage, read> W: array<u32>;
@group(0) @binding(1) var<storage, read> SCALE: array<f32>;
@group(0) @binding(2) var<storage, read> ZP: array<f32>;
@group(0) @binding(3) var<storage, read> ACT: array<u32>;
@group(0) @binding(4) var<storage, read> QM: array<f32>;
@group(0) @binding(5) var<storage, read_write> Y: array<f32>;
@group(0) @binding(6) var<storage, read> AUX: array<f32>;
@group(0) @binding(7) var<uniform> gp: GemmParams;

var<workgroup> gsh: array<i32, 1024>;

fn erf_approx(x: f32) -> f32 {
    let s = sign(x);
    let ax = abs(x);
    let t = 1.0 / (1.0 + 0.3275911 * ax);
    let poly = (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t;
    return s * (1.0 - poly * exp(-ax * ax));
}

fn gelu_f32(x: f32) -> f32 {
    return 0.5 * x * (1.0 + erf_approx(x * 0.7071067811865475));
}

fn dot_word(w: u32, aw: u32, wzp: i32, azp: i32) -> i32 {
    let w0 = i32(w & 255u) - wzp;
    let w1 = i32((w >> 8u) & 255u) - wzp;
    let w2 = i32((w >> 16u) & 255u) - wzp;
    let w3 = i32((w >> 24u) & 255u) - wzp;
    let a0 = i32(aw & 255u) - azp;
    let a1 = i32((aw >> 8u) & 255u) - azp;
    let a2 = i32((aw >> 16u) & 255u) - azp;
    let a3 = i32((aw >> 24u) & 255u) - azp;
    return w0 * a0 + w1 * a1 + w2 * a2 + w3 * a3;
}

fn epilogue(raw: i32, row: u32) -> f32 {
    let a_scale = QM[gp.q_off];
    let w_scale = SCALE[gp.row_off + row];
    var val = f32(raw) * (a_scale * w_scale);
    if (gp.bias_mode >= 1u) {
        val = val + AUX[gp.aux_off + row];
        if (gp.bias_mode == 2u) {
            val = gelu_f32(val);
        }
    }
    return val;
}

@compute @workgroup_size(128)
fn gemm_vec(@builtin(local_invocation_index) lid: u32, @builtin(workgroup_id) wid: vec3<u32>) {
    let row_in_group = lid / 32u;
    let lane = lid % 32u;
    let row = wid.x * 4u + row_in_group;
    var acc: i32 = 0i;
    if (row < gp.n) {
        let wbase = gp.w_off + row * gp.k_words;
        let abase = gp.x_row0 * gp.k_words;
        let wzp = i32(ZP[gp.row_off + row]);
        let azp = i32(QM[gp.q_off + 1u]);
        var kw = lane;
        while (kw < gp.k_words) {
            let w = W[wbase + kw];
            let aw = ACT[abase + kw];
            acc += dot_word(w, aw, wzp, azp);
            kw += 32u;
        }
    }
    gsh[lid] = acc;
    workgroupBarrier();
    if (lid < 4u) {
        let row2 = wid.x * 4u + lid;
        if (row2 < gp.n) {
            var sum: i32 = 0i;
            let base = lid * 32u;
            for (var i: u32 = 0u; i < 32u; i = i + 1u) {
                sum += gsh[base + i];
            }
            let val = epilogue(sum, row2);
            if (gp.accumulate != 0u) {
                Y[gp.y_off + row2] += val;
            } else {
                Y[gp.y_off + row2] = val;
            }
        }
    }
}

@compute @workgroup_size(128)
fn gemm_batch8(@builtin(local_invocation_index) lid: u32, @builtin(workgroup_id) wid: vec3<u32>) {
    let row_in_group = lid / 32u;
    let lane = lid % 32u;
    let row = wid.x * 4u + row_in_group;
    let tbase = gp.x_row0 + wid.y * 8u;
    var acc0: i32 = 0i; var acc1: i32 = 0i; var acc2: i32 = 0i; var acc3: i32 = 0i;
    var acc4: i32 = 0i; var acc5: i32 = 0i; var acc6: i32 = 0i; var acc7: i32 = 0i;
    if (row < gp.n) {
        let wbase = gp.w_off + row * gp.k_words;
        let wzp = i32(ZP[gp.row_off + row]);
        let azp = i32(QM[gp.q_off + 1u]);
        let kwds = gp.k_words;
        var kw = lane;
        while (kw < kwds) {
            let w = W[wbase + kw];
            if (tbase < gp.batch) { acc0 += dot_word(w, ACT[(tbase + 0u) * kwds + kw], wzp, azp); }
            if (tbase + 1u < gp.batch) { acc1 += dot_word(w, ACT[(tbase + 1u) * kwds + kw], wzp, azp); }
            if (tbase + 2u < gp.batch) { acc2 += dot_word(w, ACT[(tbase + 2u) * kwds + kw], wzp, azp); }
            if (tbase + 3u < gp.batch) { acc3 += dot_word(w, ACT[(tbase + 3u) * kwds + kw], wzp, azp); }
            if (tbase + 4u < gp.batch) { acc4 += dot_word(w, ACT[(tbase + 4u) * kwds + kw], wzp, azp); }
            if (tbase + 5u < gp.batch) { acc5 += dot_word(w, ACT[(tbase + 5u) * kwds + kw], wzp, azp); }
            if (tbase + 6u < gp.batch) { acc6 += dot_word(w, ACT[(tbase + 6u) * kwds + kw], wzp, azp); }
            if (tbase + 7u < gp.batch) { acc7 += dot_word(w, ACT[(tbase + 7u) * kwds + kw], wzp, azp); }
            kw += 32u;
        }
    }
    let shbase = (row_in_group * 32u + lane) * 8u;
    gsh[shbase + 0u] = acc0; gsh[shbase + 1u] = acc1; gsh[shbase + 2u] = acc2; gsh[shbase + 3u] = acc3;
    gsh[shbase + 4u] = acc4; gsh[shbase + 5u] = acc5; gsh[shbase + 6u] = acc6; gsh[shbase + 7u] = acc7;
    workgroupBarrier();
    if (lid < 32u) {
        let r = lid / 8u;
        let b = lid % 8u;
        let row2 = wid.x * 4u + r;
        let token = tbase + b;
        if (row2 < gp.n && token < gp.batch) {
            var sum: i32 = 0i;
            let base = r * 32u;
            for (var i: u32 = 0u; i < 32u; i = i + 1u) {
                sum += gsh[(base + i) * 8u + b];
            }
            let val = epilogue(sum, row2);
            let yoff = gp.y_off + token * gp.y_stride + row2;
            if (gp.accumulate != 0u) {
                Y[yoff] += val;
            } else {
                Y[yoff] = val;
            }
        }
    }
}
"#;

pub const QUANT_U8: &str = r#"
struct QuantParams {
    total: u32,
    rows: u32,
    cols: u32,
    x_off: u32,
    q_off_words: u32,
    qm_off: u32,
    _p0: u32,
    _p1: u32,
};

@group(0) @binding(0) var<storage, read> X: array<f32>;
@group(0) @binding(1) var<storage, read_write> Q: array<u32>;
@group(0) @binding(2) var<storage, read_write> QM: array<f32>;
@group(0) @binding(3) var<uniform> qp: QuantParams;

var<workgroup> q_min: array<f32, 256>;
var<workgroup> q_max: array<f32, 256>;
var<workgroup> q_scale: f32;
var<workgroup> q_zpf: f32;

fn round_even_f32(x: f32) -> f32 {
    let f = floor(x);
    let frac = x - f;
    if (frac > 0.5) {
        return f + 1.0;
    } else if (frac < 0.5) {
        return f;
    } else {
        let fi = i32(f);
        if ((fi & 1) == 0) {
            return f;
        }
        return f + 1.0;
    }
}

@compute @workgroup_size(256)
fn quant_u8(@builtin(local_invocation_index) tid: u32) {
    var lmin: f32 = 3.402823e38;
    var lmax: f32 = -3.402823e38;
    var i = tid;
    while (i < qp.total) {
        let v = X[qp.x_off + i];
        lmin = min(lmin, v);
        lmax = max(lmax, v);
        i += 256u;
    }
    q_min[tid] = lmin;
    q_max[tid] = lmax;
    workgroupBarrier();
    if (tid == 0u) {
        var mn: f32 = 0.0;
        var mx: f32 = 0.0;
        for (var k: u32 = 0u; k < 256u; k = k + 1u) {
            mn = min(mn, q_min[k]);
            mx = max(mx, q_max[k]);
        }
        var scale = (mx - mn) / 255.0;
        var zp: f32 = 0.0;
        if (scale == 0.0) {
            scale = 1.0;
            zp = 0.0;
        } else {
            let raw_zp = round_even_f32(-mn / scale);
            zp = clamp(raw_zp, 0.0, 255.0);
        }
        q_scale = scale;
        q_zpf = zp;
        QM[qp.qm_off] = scale;
        QM[qp.qm_off + 1u] = zp;
    }
    workgroupBarrier();
    let scale = q_scale;
    let zp = i32(q_zpf);
    let words = qp.total / 4u;
    var w = tid;
    while (w < words) {
        let xb = qp.x_off + w * 4u;
        var packed: u32 = 0u;
        for (var j: u32 = 0u; j < 4u; j = j + 1u) {
            let qf = round_even_f32(X[xb + j] / scale) + f32(zp);
            let q = u32(clamp(qf, 0.0, 255.0));
            packed = packed | (q << (j * 8u));
        }
        Q[qp.q_off_words + w] = packed;
        w += 256u;
    }
}
"#;

pub const NORM_ROWS: &str = r#"
struct NormParams {
    rows: u32,
    cols: u32,
    x_off: u32,
    y_off: u32,
    w_off: u32,
    b_off: u32,
    eps: f32,
    _pad: u32,
};

@group(0) @binding(0) var<storage, read> X: array<f32>;
@group(0) @binding(1) var<storage, read> W: array<f32>;
@group(0) @binding(2) var<storage, read_write> Y: array<f32>;
@group(0) @binding(3) var<uniform> np: NormParams;

var<workgroup> n_sh: array<f32, 128>;

@compute @workgroup_size(128)
fn layernorm_rows(@builtin(local_invocation_index) tid: u32, @builtin(workgroup_id) wid: vec3<u32>) {
    let row = wid.x;
    let base = np.x_off + row * np.cols;
    var s: f32 = 0.0;
    var c = tid;
    while (c < np.cols) {
        s += X[base + c];
        c += 128u;
    }
    n_sh[tid] = s;
    workgroupBarrier();
    var total: f32 = 0.0;
    for (var k: u32 = 0u; k < 128u; k = k + 1u) {
        total += n_sh[k];
    }
    let mean = total / f32(np.cols);
    workgroupBarrier();
    var vs: f32 = 0.0;
    c = tid;
    while (c < np.cols) {
        let d = X[base + c] - mean;
        vs += d * d;
        c += 128u;
    }
    n_sh[tid] = vs;
    workgroupBarrier();
    var vtotal: f32 = 0.0;
    for (var k2: u32 = 0u; k2 < 128u; k2 = k2 + 1u) {
        vtotal += n_sh[k2];
    }
    let inv = 1.0 / sqrt(vtotal / f32(np.cols) + np.eps);
    c = tid;
    while (c < np.cols) {
        let x = X[base + c];
        let y = (x - mean) * inv * W[np.w_off + c] + W[np.b_off + c];
        Y[np.y_off + row * np.cols + c] = y;
        c += 128u;
    }
}

@compute @workgroup_size(128)
fn rmsnorm_rows(@builtin(local_invocation_index) tid: u32, @builtin(workgroup_id) wid: vec3<u32>) {
    let row = wid.x;
    let base = np.x_off + row * np.cols;
    var s: f32 = 0.0;
    var c = tid;
    while (c < np.cols) {
        let x = X[base + c];
        s += x * x;
        c += 128u;
    }
    n_sh[tid] = s;
    workgroupBarrier();
    var total: f32 = 0.0;
    for (var k: u32 = 0u; k < 128u; k = k + 1u) {
        total += n_sh[k];
    }
    let inv = 1.0 / sqrt(total / f32(np.cols) + np.eps);
    c = tid;
    while (c < np.cols) {
        let x = X[base + c];
        Y[np.y_off + row * np.cols + c] = (x * inv) * W[np.w_off + c];
        c += 128u;
    }
}
"#;

pub const Q_ROPE: &str = r#"
struct RopeParams {
    s: u32,
    start_pos: u32,
    qkv_stride: u32,
    q_off: u32,
    w_off: u32,
    inv_off: u32,
    qout_stride: u32,
    _pad: u32,
};

@group(0) @binding(0) var<storage, read> QKV: array<f32>;
@group(0) @binding(1) var<storage, read> DEC: array<f32>;
@group(0) @binding(2) var<storage, read_write> QOUT: array<f32>;
@group(0) @binding(3) var<uniform> rp: RopeParams;

var<workgroup> qr_sh: array<f32, 128>;

@compute @workgroup_size(128)
fn q_norm_rope(@builtin(local_invocation_index) tid: u32, @builtin(workgroup_id) wid: vec3<u32>) {
    let h = wid.x;
    let i = wid.y;
    let d = tid;
    let base = i * rp.qkv_stride + rp.q_off + h * 128u;
    let x = QKV[base + d];
    qr_sh[d] = x * x;
    workgroupBarrier();
    var s: f32 = 0.0;
    for (var k: u32 = 0u; k < 128u; k = k + 1u) {
        s += qr_sh[k];
    }
    let inv = 1.0 / sqrt(s / 128.0 + 1e-6);
    let xn = (x * inv) * DEC[rp.w_off + d];
    workgroupBarrier();
    qr_sh[d] = xn;
    workgroupBarrier();
    let partner = qr_sh[d ^ 64u];
    let j = d & 63u;
    let angle = f32(rp.start_pos + i) * DEC[rp.inv_off + j];
    let c = cos(angle);
    let sn = sin(angle);
    var outv: f32;
    if (d < 64u) {
        outv = xn * c - partner * sn;
    } else {
        outv = xn * c + partner * sn;
    }
    QOUT[i * rp.qout_stride + h * 128u + d] = outv;
}
"#;

pub const K_ROPE_CACHE: &str = r#"
struct KRopeParams {
    s: u32,
    start_pos: u32,
    layer: u32,
    qkv_stride: u32,
    k_off: u32,
    v_off: u32,
    w_off: u32,
    inv_off: u32,
    max_len: u32,
    _p0: u32,
    _p1: u32,
    _p2: u32,
};

@group(0) @binding(0) var<storage, read> QKV: array<f32>;
@group(0) @binding(1) var<storage, read> DEC: array<f32>;
@group(0) @binding(2) var<storage, read_write> KCACHE: array<f32>;
@group(0) @binding(3) var<storage, read_write> VCACHE: array<f32>;
@group(0) @binding(4) var<uniform> kp: KRopeParams;

var<workgroup> kr_sh: array<f32, 128>;

@compute @workgroup_size(128)
fn k_rope_cache(@builtin(local_invocation_index) tid: u32, @builtin(workgroup_id) wid: vec3<u32>) {
    let h = wid.x; // kv head 0..7
    let i = wid.y;
    let d = tid;
    let kbase = i * kp.qkv_stride + kp.k_off + h * 128u;
    let x = QKV[kbase + d];
    kr_sh[d] = x * x;
    workgroupBarrier();
    var s: f32 = 0.0;
    for (var k: u32 = 0u; k < 128u; k = k + 1u) {
        s += kr_sh[k];
    }
    let inv = 1.0 / sqrt(s / 128.0 + 1e-6);
    let xn = (x * inv) * DEC[kp.w_off + d];
    workgroupBarrier();
    kr_sh[d] = xn;
    workgroupBarrier();
    let partner = kr_sh[d ^ 64u];
    let j = d & 63u;
    let pos = kp.start_pos + i;
    let angle = f32(pos) * DEC[kp.inv_off + j];
    let c = cos(angle);
    let sn = sin(angle);
    var outv: f32;
    if (d < 64u) {
        outv = xn * c - partner * sn;
    } else {
        outv = xn * c + partner * sn;
    }
    let cbase = ((kp.layer * kp.max_len + pos) * 8u + h) * 128u;
    KCACHE[cbase + d] = outv;
    VCACHE[cbase + d] = QKV[i * kp.qkv_stride + kp.v_off + h * 128u + d];
}
"#;

pub const DEC_ATTN: &str = r#"
struct DecAttnParams {
    s: u32,
    start_pos: u32,
    layer: u32,
    max_len: u32,
    scale: f32,
    q_stride: u32,
    o_stride: u32,
    _pad: u32,
};

@group(0) @binding(0) var<storage, read> QROT: array<f32>;
@group(0) @binding(1) var<storage, read> KCACHE: array<f32>;
@group(0) @binding(2) var<storage, read> VCACHE: array<f32>;
@group(0) @binding(3) var<storage, read_write> OUT: array<f32>;
@group(0) @binding(4) var<uniform> dp: DecAttnParams;

var<workgroup> da_scores: array<f32, 512>;
var<workgroup> da_q: array<f32, 128>;
var<workgroup> da_tmp: array<f32, 128>;

@compute @workgroup_size(128)
fn dec_attn(@builtin(local_invocation_index) tid: u32, @builtin(workgroup_id) wid: vec3<u32>) {
    let h = wid.x; // q head 0..15
    let i = wid.y;
    let pos = dp.start_pos + i;
    let kvh = h / 2u;
    let d = tid;
    da_q[d] = QROT[i * dp.q_stride + h * 128u + d];
    workgroupBarrier();

    var lmax: f32 = -3.402823e38;
    var j = d;
    while (j <= pos) {
        let kbase = ((dp.layer * dp.max_len + j) * 8u + kvh) * 128u;
        var dot: f32 = 0.0;
        for (var k: u32 = 0u; k < 128u; k = k + 1u) {
            dot += da_q[k] * KCACHE[kbase + k];
        }
        let s = dot * dp.scale;
        da_scores[j] = s;
        lmax = max(lmax, s);
        j += 128u;
    }
    da_tmp[d] = lmax;
    workgroupBarrier();
    var mx: f32 = da_tmp[0];
    for (var k2: u32 = 1u; k2 < 128u; k2 = k2 + 1u) {
        mx = max(mx, da_tmp[k2]);
    }
    workgroupBarrier();

    var lsum: f32 = 0.0;
    j = d;
    while (j <= pos) {
        let e = exp(da_scores[j] - mx);
        da_scores[j] = e;
        lsum += e;
        j += 128u;
    }
    da_tmp[d] = lsum;
    workgroupBarrier();
    var sum: f32 = 0.0;
    for (var k3: u32 = 0u; k3 < 128u; k3 = k3 + 1u) {
        sum += da_tmp[k3];
    }
    let inv_sum = 1.0 / sum;
    j = d;
    while (j <= pos) {
        da_scores[j] = da_scores[j] * inv_sum;
        j += 128u;
    }
    workgroupBarrier();

    var acc: f32 = 0.0;
    for (var jj: u32 = 0u; jj <= pos; jj = jj + 1u) {
        let vbase = ((dp.layer * dp.max_len + jj) * 8u + kvh) * 128u;
        acc += da_scores[jj] * VCACHE[vbase + d];
    }
    OUT[i * dp.o_stride + h * 128u + d] = acc;
}
"#;

pub const ENC_ATTN: &str = r#"
struct EncAttnParams {
    tokens: u32,
    qkv_stride: u32,
    q_off: u32,
    k_off: u32,
    v_off: u32,
    out_stride: u32,
    scale: f32,
    _pad: u32,
};

@group(0) @binding(0) var<storage, read> QKV: array<f32>;
@group(0) @binding(1) var<storage, read_write> OUT: array<f32>;
@group(0) @binding(2) var<uniform> ep: EncAttnParams;

var<workgroup> ea_scores: array<f32, 104>;
var<workgroup> ea_q: array<f32, 64>;

@compute @workgroup_size(64)
fn enc_attn(@builtin(local_invocation_index) tid: u32, @builtin(workgroup_id) wid: vec3<u32>) {
    let h = wid.x; // head 0..13
    let t = wid.y;
    let d = tid;
    let block_start = (t / 104u) * 104u;
    var block_end = block_start + 104u;
    if (block_end > ep.tokens) {
        block_end = ep.tokens;
    }
    let blen = block_end - block_start;
    ea_q[d] = QKV[t * ep.qkv_stride + ep.q_off + h * 64u + d];
    workgroupBarrier();

    var idx = d;
    while (idx < blen) {
        let j = block_start + idx;
        var dot: f32 = 0.0;
        for (var k: u32 = 0u; k < 64u; k = k + 1u) {
            dot += ea_q[k] * QKV[j * ep.qkv_stride + ep.k_off + h * 64u + k];
        }
        ea_scores[idx] = dot * ep.scale;
        idx += 64u;
    }
    workgroupBarrier();

    var mx: f32 = -3.402823e38;
    for (var i: u32 = 0u; i < blen; i = i + 1u) {
        mx = max(mx, ea_scores[i]);
    }
    workgroupBarrier();
    idx = d;
    while (idx < blen) {
        ea_scores[idx] = exp(ea_scores[idx] - mx);
        idx += 64u;
    }
    workgroupBarrier();
    var sum: f32 = 0.0;
    for (var i2: u32 = 0u; i2 < blen; i2 = i2 + 1u) {
        sum += ea_scores[i2];
    }
    let inv = 1.0 / sum;
    var acc: f32 = 0.0;
    for (var k2: u32 = 0u; k2 < blen; k2 = k2 + 1u) {
        let j2 = block_start + k2;
        acc += ea_scores[k2] * QKV[j2 * ep.qkv_stride + ep.v_off + h * 64u + d];
    }
    OUT[t * ep.out_stride + h * 64u + d] = acc * inv;
}
"#;

pub const EMBED_INJECT: &str = r#"
struct EmbedParams {
    s: u32,
    audio_len: u32,
    audio_token_id: u32,
    embed_scale: f32,
    embed_zp: f32,
    words_per_row: u32,
    audio_stride: u32,
    out_stride: u32,
};

@group(0) @binding(0) var<storage, read> EMBED: array<u32>;
@group(0) @binding(1) var<storage, read> IDS: array<u32>;
@group(0) @binding(2) var<storage, read> AUDIO: array<f32>;
@group(0) @binding(3) var<storage, read_write> OUT: array<f32>;
@group(0) @binding(4) var<uniform> mp: EmbedParams;

var<workgroup> ei_sh: array<u32, 4>;

@compute @workgroup_size(256)
fn embed_inject(@builtin(local_invocation_index) tid: u32, @builtin(workgroup_id) wid: vec3<u32>) {
    let i = wid.x;
    if (i >= mp.s) {
        return;
    }
    if (tid == 0u) {
        var rank: u32 = 0u;
        var q: u32 = 0u;
        while (q < i) {
            if (IDS[q] == mp.audio_token_id) {
                rank += 1u;
            }
            q += 1u;
        }
        ei_sh[0] = rank;
    }
    workgroupBarrier();
    let id = IDS[i];
    let obase = i * mp.out_stride + tid * 4u;
    if (id == mp.audio_token_id) {
        var rank = ei_sh[0];
        if (mp.audio_len == 0u) {
            rank = 0u;
        } else if (rank >= mp.audio_len) {
            rank = mp.audio_len - 1u;
        }
        let abase = rank * mp.audio_stride + tid * 4u;
        for (var k: u32 = 0u; k < 4u; k = k + 1u) {
            OUT[obase + k] = AUDIO[abase + k];
        }
    } else {
        let w = EMBED[id * mp.words_per_row + tid];
        for (var k2: u32 = 0u; k2 < 4u; k2 = k2 + 1u) {
            let b = f32((w >> (k2 * 8u)) & 255u);
            OUT[obase + k2] = (b - mp.embed_zp) * mp.embed_scale;
        }
    }
}
"#;

pub const SILU_MUL: &str = r#"
struct SiluParams {
    total: u32,
    cols: u32,
    stride: u32,
    gate_off: u32,
    up_off: u32,
    _p0: u32,
    _p1: u32,
    _p2: u32,
};

@group(0) @binding(0) var<storage, read> G: array<f32>;
@group(0) @binding(1) var<storage, read_write> OUT: array<f32>;
@group(0) @binding(2) var<uniform> sp: SiluParams;

@compute @workgroup_size(256)
fn silu_mul(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_index) _tid: u32) {
    let idx = gid.x;
    if (idx >= sp.total) {
        return;
    }
    let row = idx / sp.cols;
    let c = idx % sp.cols;
    let base = row * sp.stride;
    let g = G[base + sp.gate_off + c];
    let u = G[base + sp.up_off + c];
    let sig = 1.0 / (1.0 + exp(-g));
    OUT[idx] = (g * sig) * u;
}
"#;

pub const ENC_INIT: &str = r#"
struct EncInitParams {
    tokens: u32,
    cols: u32,
    conv_off: u32,
    pos_off: u32,
    pos_mod: u32,
    _p0: u32,
    _p1: u32,
    _p2: u32,
};

@group(0) @binding(0) var<storage, read> CONV: array<f32>;
@group(0) @binding(1) var<storage, read> AUX: array<f32>;
@group(0) @binding(2) var<storage, read_write> OUT: array<f32>;
@group(0) @binding(3) var<uniform> ip: EncInitParams;

@compute @workgroup_size(256)
fn enc_init(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_index) _tid: u32) {
    let idx = gid.x;
    let total = ip.tokens * ip.cols;
    if (idx >= total) {
        return;
    }
    let t = idx / ip.cols;
    let c = idx % ip.cols;
    let pr = (t % ip.pos_mod) * ip.cols;
    OUT[idx] = CONV[ip.conv_off + idx] + AUX[ip.pos_off + pr + c];
}
"#;

pub const ROW_ABSMAX: &str = r#"
struct AbsMaxParams {
    rows: u32,
    cols: u32,
    x_off: u32,
    y_off: u32,
    _p0: u32,
    _p1: u32,
    _p2: u32,
    _p3: u32,
};

@group(0) @binding(0) var<storage, read> X: array<f32>;
@group(0) @binding(1) var<storage, read_write> OUT: array<f32>;
@group(0) @binding(2) var<uniform> ap: AbsMaxParams;

var<workgroup> ra_sh: array<f32, 256>;

@compute @workgroup_size(256)
fn row_absmax(@builtin(local_invocation_index) tid: u32, @builtin(workgroup_id) wid: vec3<u32>) {
    let row = wid.x;
    if (row >= ap.rows) {
        return;
    }
    let base = ap.x_off + row * ap.cols;
    var m: f32 = 0.0;
    var c = tid;
    while (c < ap.cols) {
        let v = abs(X[base + c]);
        if (v > m) {
            m = v;
        }
        c += 256u;
    }
    ra_sh[tid] = m;
    workgroupBarrier();
    if (tid == 0u) {
        var mx: f32 = 0.0;
        for (var k: u32 = 0u; k < 256u; k = k + 1u) {
            mx = max(mx, ra_sh[k]);
        }
        OUT[ap.y_off + row] = mx;
    }
}
"#;

pub const IM2COL: &str = r#"
struct Im2ColParams {
    c: u32,
    h: u32,
    w: u32,
    hout: u32,
    wout: u32,
    p: u32,
    total: u32,
    x_off: u32,
};

@group(0) @binding(0) var<storage, read> IN: array<f32>;
@group(0) @binding(1) var<storage, read_write> OUT: array<f32>;
@group(0) @binding(2) var<uniform> cp: Im2ColParams;

@compute @workgroup_size(256)
fn im2col(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_index) _tid: u32) {
    let idx = gid.x;
    if (idx >= cp.total) {
        return;
    }
    let k = idx / cp.p;
    let pos = idx % cp.p;
    let c_in = k / 9u;
    let rem = k % 9u;
    let kr = rem / 3u;
    let kc = rem % 3u;
    let oh = pos / cp.wout;
    let ow = pos % cp.wout;
    let ih = i32(oh * 2u + kr) - 1;
    let iw = i32(ow * 2u + kc) - 1;
    var val: f32 = 0.0;
    if (ih >= 0 && ih < i32(cp.h) && iw >= 0 && iw < i32(cp.w)) {
        val = IN[cp.x_off + (c_in * cp.h + u32(ih)) * cp.w + u32(iw)];
    }
    OUT[idx] = val;
}
"#;

pub const GEMM_F32: &str = r#"
struct GemmF32Params {
    m: u32,
    k: u32,
    p: u32,
    bias_mode: u32,
    _p0: u32,
    _p1: u32,
    _p2: u32,
    _p3: u32,
};

@group(0) @binding(0) var<storage, read> W: array<f32>;
@group(0) @binding(1) var<storage, read> X: array<f32>;
@group(0) @binding(2) var<storage, read_write> Y: array<f32>;
@group(0) @binding(3) var<storage, read> BIAS: array<f32>;
@group(0) @binding(4) var<uniform> gp: GemmF32Params;

var<workgroup> gf_w: array<f32, 256>;
var<workgroup> gf_x: array<f32, 256>;

fn erf_approx(x: f32) -> f32 {
    let s = sign(x);
    let ax = abs(x);
    let t = 1.0 / (1.0 + 0.3275911 * ax);
    let poly = (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t;
    return s * (1.0 - poly * exp(-ax * ax));
}

fn gelu_f32(x: f32) -> f32 {
    return 0.5 * x * (1.0 + erf_approx(x * 0.7071067811865475));
}

@compute @workgroup_size(256)
fn gemm_f32(@builtin(local_invocation_index) lid: u32, @builtin(workgroup_id) wid: vec3<u32>) {
    let tx = lid % 16u;
    let ty = lid / 16u;
    let m0 = wid.y * 16u;
    let p0 = wid.x * 16u;
    var acc: f32 = 0.0;
    var k0: u32 = 0u;
    while (k0 < gp.k) {
        let mrow = m0 + ty;
        let kcol = k0 + tx;
        var wv: f32 = 0.0;
        if (mrow < gp.m && kcol < gp.k) {
            wv = W[mrow * gp.k + kcol];
        }
        gf_w[ty * 16u + tx] = wv;
        let krow = k0 + ty;
        let pcol = p0 + tx;
        var xv: f32 = 0.0;
        if (krow < gp.k && pcol < gp.p) {
            xv = X[krow * gp.p + pcol];
        }
        gf_x[ty * 16u + tx] = xv;
        workgroupBarrier();
        for (var kk: u32 = 0u; kk < 16u; kk = kk + 1u) {
            acc += gf_w[ty * 16u + kk] * gf_x[kk * 16u + tx];
        }
        workgroupBarrier();
        k0 += 16u;
    }
    let mrow2 = m0 + ty;
    let pcol2 = p0 + tx;
    if (mrow2 < gp.m && pcol2 < gp.p) {
        var val = acc;
        if (gp.bias_mode >= 1u) {
            val = val + BIAS[mrow2];
            if (gp.bias_mode == 2u) {
                val = gelu_f32(val);
            }
        }
        Y[mrow2 * gp.p + pcol2] = val;
    }
}
"#;

pub const TRANSPOSE_STORE: &str = r#"
struct TransposeParams {
    m: u32,
    p: u32,
    src_off: u32,
    dst_row0: u32,
    dst_stride: u32,
    _p0: u32,
    _p1: u32,
    _p2: u32,
};

@group(0) @binding(0) var<storage, read> SRC: array<f32>;
@group(0) @binding(1) var<storage, read_write> DST: array<f32>;
@group(0) @binding(2) var<uniform> tp: TransposeParams;

@compute @workgroup_size(256)
fn transpose_store(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_index) _tid: u32) {
    let idx = gid.x;
    let total = tp.m * tp.p;
    if (idx >= total) {
        return;
    }
    let o = idx / tp.p;
    let t = idx % tp.p;
    DST[(tp.dst_row0 + t) * tp.dst_stride + o] = SRC[tp.src_off + idx];
}
"#;
