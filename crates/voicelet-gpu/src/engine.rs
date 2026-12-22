use std::fs::File;
use std::path::Path;
use std::time::Instant;

use anyhow::{anyhow, bail, ensure, Context, Result};
use bytemuck::{Pod, Zeroable};

use crate::gpu::{BindSpec, Gpu, Kernel, ParamsArena, Res};
use crate::mel::WhisperMel;
use crate::onnx::{self, OnnxFile, TensorData};
use crate::tokenizer::Tokenizer;
use crate::wgsl;

pub const MAX_SEQ: usize = 512;
pub const MAX_AUDIO_TOK: usize = 512;
pub const MAX_TOTAL_LEN: usize = 512;
pub const MAX_NEW_TOKENS: usize = 512;

const ENC_DIM: usize = 896;
const ENC_FFN: usize = 3584;
const ENC_LAYERS: usize = 18;
const AUDIO_DIM: usize = 1024;
const DEC_DIM: usize = 1024;
const DEC_LAYERS: usize = 28;
const VOCAB: usize = 151936;
const KV_HEADS: usize = 8;
const HEAD_DIM: usize = 128;
const MAX_CONV_CHUNKS: usize = 40;

const QSTRIDE: usize = 8; // f32 slots per qmeta slot (scale, zp, padding)
const QMETA_SLOTS: usize = 8;

// ---------------- parameter structs (layout == WGSL) ----------------

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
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
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
struct QuantParams {
    total: u32,
    rows: u32,
    cols: u32,
    x_off: u32,
    q_off_words: u32,
    qm_off: u32,
    _p0: u32,
    _p1: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
struct NormParams {
    rows: u32,
    cols: u32,
    x_off: u32,
    y_off: u32,
    w_off: u32,
    b_off: u32,
    eps: f32,
    _pad: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
struct RopeParams {
    s: u32,
    start_pos: u32,
    qkv_stride: u32,
    q_off: u32,
    w_off: u32,
    inv_off: u32,
    qout_stride: u32,
    _pad: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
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
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
struct DecAttnParams {
    s: u32,
    start_pos: u32,
    layer: u32,
    max_len: u32,
    scale: f32,
    q_stride: u32,
    o_stride: u32,
    _pad: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
struct EncAttnParams {
    tokens: u32,
    qkv_stride: u32,
    q_off: u32,
    k_off: u32,
    v_off: u32,
    out_stride: u32,
    scale: f32,
    _pad: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
struct EmbedParams {
    s: u32,
    audio_len: u32,
    audio_token_id: u32,
    embed_scale: f32,
    embed_zp: f32,
    words_per_row: u32,
    audio_stride: u32,
    out_stride: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
struct SiluParams {
    total: u32,
    cols: u32,
    stride: u32,
    gate_off: u32,
    up_off: u32,
    _p0: u32,
    _p1: u32,
    _p2: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
struct EncInitParams {
    tokens: u32,
    cols: u32,
    conv_off: u32,
    pos_off: u32,
    pos_mod: u32,
    _p0: u32,
    _p1: u32,
    _p2: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
struct AbsMaxParams {
    rows: u32,
    cols: u32,
    x_off: u32,
    y_off: u32,
    _p0: u32,
    _p1: u32,
    _p2: u32,
    _p3: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
struct Im2ColParams {
    c: u32,
    h: u32,
    w: u32,
    hout: u32,
    wout: u32,
    p: u32,
    total: u32,
    x_off: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
struct GemmF32Params {
    m: u32,
    k: u32,
    p: u32,
    bias_mode: u32,
    _p0: u32,
    _p1: u32,
    _p2: u32,
    _p3: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
struct TransposeParams {
    m: u32,
    p: u32,
    src_off: u32,
    dst_row0: u32,
    dst_stride: u32,
    _p0: u32,
    _p1: u32,
    _p2: u32,
}

// ---------------- model metadata ----------------

#[derive(Clone, Copy)]
#[allow(dead_code)]
struct MatInfo {
    w_off: u32,
    row_off: u32,
    n: u32,
    k: u32,
}

#[derive(Clone, Copy)]
struct EncMats {
    qkv: MatInfo,
    out_proj: MatInfo,
    fc1: MatInfo,
    fc2: MatInfo,
}

#[derive(Clone, Copy)]
struct EncAux {
    attn_ln_w: u32,
    attn_ln_b: u32,
    final_ln_w: u32,
    final_ln_b: u32,
    qkv_bias: u32,
    out_bias: u32,
    fc1_bias: u32,
    fc2_bias: u32,
}

#[derive(Clone, Copy)]
struct DecMats {
    qkv: MatInfo,
    o: MatInfo,
    gate_up: MatInfo,
    down: MatInfo,
}

#[derive(Clone, Copy)]
struct DecAux {
    input_ln: u32,
    q_norm: u32,
    k_norm: u32,
    post_ln: u32,
}

struct PackBuilder {
    weights: Vec<u32>,
    scales: Vec<f32>,
    zps: Vec<f32>,
}

impl PackBuilder {
    fn new() -> Self {
        Self {
            weights: Vec::new(),
            scales: Vec::new(),
            zps: Vec::new(),
        }
    }

    fn pack_matrix(
        &mut self,
        onnx: &OnnxFile,
        file: &mut File,
        w_name: &str,
        expect_in: usize,
        expect_out: usize,
        signed_flip: bool,
    ) -> Result<MatInfo> {
        let t = onnx.tensor(w_name)?;
        ensure!(t.dims.len() == 2, "weight {w_name} not 2-D");
        let k = t.dims[0] as usize;
        let n = t.dims[1] as usize;
        ensure!(
            k == expect_in && n == expect_out,
            "{w_name}: dims [{k},{n}] expected [{expect_in},{expect_out}]"
        );
        ensure!(
            k.is_multiple_of(4),
            "weight {w_name}: K={k} not multiple of 4"
        );
        let dtype = t.dtype;
        ensure!(
            dtype == onnx::DT_UINT8 || dtype == onnx::DT_INT8,
            "{w_name}: unexpected dtype {dtype}"
        );
        let raw = onnx::read_raw_tensor(t, file)?;
        ensure!(
            raw.len() == k * n,
            "{w_name}: raw len {} != {}",
            raw.len(),
            k * n
        );
        let packed = transpose_pack_u8(&raw, k, n, signed_flip);
        let w_off = self.weights.len() as u32;
        let mut chunks = packed.chunks_exact(4);
        for c in &mut chunks {
            let w = u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
            self.weights.push(w);
        }
        ensure!(
            chunks.remainder().is_empty(),
            "{w_name}: packed length not multiple of 4"
        );

        let prefix = w_name
            .strip_suffix("_quantized")
            .ok_or_else(|| anyhow!("weight name {w_name} lacks _quantized suffix"))?;
        let scale_name = format!("{prefix}_scale");
        let zp_name = format!("{prefix}_zero_point");
        let scales = onnx::read_f32_tensor(onnx.tensor(&scale_name)?, file)
            .with_context(|| format!("read scale {scale_name}"))?;
        ensure!(
            scales.len() == n,
            "{scale_name}: len {} != {n}",
            scales.len()
        );
        let zps_raw = read_int_values(onnx, file, &zp_name)?;
        ensure!(
            zps_raw.len() == n,
            "{zp_name}: len {} != {n}",
            zps_raw.len()
        );
        let row_off = self.scales.len() as u32;
        self.scales.extend_from_slice(&scales);
        if signed_flip {
            // INT8 symmetric -> UINT8 with zero point 128.
            ensure!(
                zps_raw.iter().all(|&z| z == 0),
                "{zp_name}: expected symmetric zero points"
            );
            self.zps.extend(std::iter::repeat_n(128.0f32, n));
        } else {
            self.zps.extend(zps_raw.iter().map(|&z| z as f32));
        }
        Ok(MatInfo {
            w_off,
            row_off,
            n: n as u32,
            k: k as u32,
        })
    }
}

fn read_int_values(onnx_file: &OnnxFile, file: &mut File, name: &str) -> Result<Vec<i32>> {
    let t = onnx_file.tensor(name)?;
    match &t.data {
        TensorData::I32(v) => Ok(v.clone()),
        TensorData::F32(v) => Ok(v.iter().map(|&x| x.round() as i32).collect()),
        TensorData::RawFile { .. } | TensorData::OwnedRaw(_) => {
            let raw = onnx::read_raw_tensor(t, file)?;
            match t.dtype {
                onnx::DT_UINT8 => Ok(raw.iter().map(|&b| b as i32).collect()),
                onnx::DT_INT8 => Ok(raw.iter().map(|&b| b as i8 as i32).collect()),
                onnx::DT_INT32 => Ok(raw
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|c| i32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                    .collect()),
                other => bail!("{name}: unsupported int dtype {other}"),
            }
        }
        TensorData::Missing => bail!("{name}: missing tensor data"),
    }
}

fn read_scalar_f32(onnx_file: &OnnxFile, file: &mut File, name: &str) -> Result<f32> {
    let v = onnx::read_f32_tensor(onnx_file.tensor(name)?, file)?;
    ensure!(v.len() == 1, "{name}: expected scalar, got len {}", v.len());
    Ok(v[0])
}

fn transpose_pack_u8(raw: &[u8], k: usize, n: usize, flip: bool) -> Vec<u8> {
    // raw is [K, N] row-major (in, out); output is [N, K] row-major (out, in).
    let mut out = vec![0u8; n * k];
    const BLOCK: usize = 64;
    let mut ob = 0usize;
    while ob < n {
        let nb = BLOCK.min(n - ob);
        for kk in 0..k {
            let src = &raw[kk * n + ob..kk * n + ob + nb];
            for i in 0..nb {
                let b = src[i];
                out[(ob + i) * k + kk] = if flip { b ^ 0x80 } else { b };
            }
        }
        ob += nb;
    }
    out
}

fn transpose_f32(src: &[f32], rows: usize, cols: usize) -> Vec<f32> {
    // [rows, cols] -> [cols, rows]
    let mut out = vec![0.0f32; rows * cols];
    const BLOCK: usize = 32;
    let mut cb = 0usize;
    while cb < cols {
        let nb = BLOCK.min(cols - cb);
        for r in 0..rows {
            let s = &src[r * cols + cb..r * cols + cb + nb];
            for i in 0..nb {
                out[(cb + i) * rows + r] = s[i];
            }
        }
        cb += nb;
    }
    out
}

fn push_f32(dst: &mut Vec<f32>, vals: &[f32]) -> u32 {
    let off = dst.len() as u32;
    dst.extend_from_slice(vals);
    off
}

// ---------------- bind group bundles ----------------

struct GemmBindPair {
    vec_bg: wgpu::BindGroup,
    batch_bg: wgpu::BindGroup,
}

struct Binds {
    // encoder
    enc_qkv: GemmBindPair,
    enc_out: GemmBindPair,
    enc_fc1: GemmBindPair,
    enc_fc2: GemmBindPair,
    enc_proj1: GemmBindPair,
    enc_proj2: GemmBindPair,
    enc_q_ln1: wgpu::BindGroup,
    enc_q_attn: wgpu::BindGroup,
    enc_q_ffn: wgpu::BindGroup,
    enc_q_tmp: wgpu::BindGroup,
    enc_ln: wgpu::BindGroup,
    enc_init: wgpu::BindGroup,
    enc_attn: wgpu::BindGroup,
    enc_rowmax: wgpu::BindGroup,
    // decoder
    dec_qkv: GemmBindPair,
    dec_o: GemmBindPair,
    dec_gate_up: GemmBindPair,
    dec_down: GemmBindPair,
    dec_lm_vec: wgpu::BindGroup,
    dec_q_h: wgpu::BindGroup,
    dec_q_attn: wgpu::BindGroup,
    dec_q_act: wgpu::BindGroup,
    dec_rmsnorm: wgpu::BindGroup,
    dec_q_rope: wgpu::BindGroup,
    dec_k_rope: wgpu::BindGroup,
    dec_attn: wgpu::BindGroup,
    embed: wgpu::BindGroup,
    silu: wgpu::BindGroup,
    // conv
    im2col_in: wgpu::BindGroup,
    im2col_a: wgpu::BindGroup,
    im2col_b: wgpu::BindGroup,
    conv_g1: wgpu::BindGroup,
    conv_g2: wgpu::BindGroup,
    conv_g3: wgpu::BindGroup,
    conv_g4: wgpu::BindGroup,
    conv_store: wgpu::BindGroup,
}

struct Kernels {
    gemm_vec: Kernel,
    gemm_batch: Kernel,
    quant: Kernel,
    ln: Kernel,
    rmsnorm: Kernel,
    q_rope: Kernel,
    k_rope: Kernel,
    dec_attn: Kernel,
    enc_attn: Kernel,
    embed: Kernel,
    silu: Kernel,
    enc_init: Kernel,
    row_absmax: Kernel,
    im2col: Kernel,
    gemm_f32: Kernel,
    transpose: Kernel,
}

#[allow(dead_code)] // fields are ownership holders for GPU buffers
struct Buffers {
    params: wgpu::Buffer,
    qmeta: wgpu::Buffer,
    ids: wgpu::Buffer,

    enc_w: wgpu::Buffer,
    enc_scale: wgpu::Buffer,
    enc_zp: wgpu::Buffer,
    enc_aux: wgpu::Buffer,
    dec_w: wgpu::Buffer,
    dec_scale: wgpu::Buffer,
    dec_zp: wgpu::Buffer,
    dec_aux: wgpu::Buffer,
    embed_q: wgpu::Buffer,
    k_cache: wgpu::Buffer,
    v_cache: wgpu::Buffer,

    // encoder activations
    enc_conv: wgpu::Buffer,
    enc_x: wgpu::Buffer,
    enc_h: wgpu::Buffer,
    enc_q8: wgpu::Buffer,
    enc_qkv: wgpu::Buffer,
    enc_attn: wgpu::Buffer,
    enc_attn_q8: wgpu::Buffer,
    enc_ffn: wgpu::Buffer,
    enc_ffn_q8: wgpu::Buffer,
    enc_tmp: wgpu::Buffer,
    enc_tmp_q8: wgpu::Buffer,
    audio_feat: wgpu::Buffer,
    rowmax: wgpu::Buffer,

    // decoder activations
    dec_x: wgpu::Buffer,
    dec_h: wgpu::Buffer,
    dec_q8: wgpu::Buffer,
    dec_qkv: wgpu::Buffer,
    dec_q_rot: wgpu::Buffer,
    dec_attn: wgpu::Buffer,
    dec_attn_q8: wgpu::Buffer,
    dec_gate_up: wgpu::Buffer,
    dec_act: wgpu::Buffer,
    dec_act_q8: wgpu::Buffer,
    logits: wgpu::Buffer,
    logits_staging: wgpu::Buffer,

    // conv
    conv_in: wgpu::Buffer,
    col_buf: wgpu::Buffer,
    y_a: wgpu::Buffer,
    y_b: wgpu::Buffer,
    y_c: wgpu::Buffer,
    y_d: wgpu::Buffer,
    conv_w1: wgpu::Buffer,
    conv_b1: wgpu::Buffer,
    conv_w2: wgpu::Buffer,
    conv_b2: wgpu::Buffer,
    conv_w3: wgpu::Buffer,
    conv_b3: wgpu::Buffer,
    conv_w4: wgpu::Buffer,
}

struct ConvMeta {
    w1: usize,
    w2: usize,
    w3: usize,
    w4: usize,
}

pub struct Transcription {
    pub text: String,
    pub tokens: Vec<String>,
    pub token_ids: Vec<u32>,
    pub frames: usize,
    pub audio_tokens: usize,
    pub prompt_tokens: usize,
    pub mel_ms: f64,
    pub conv_ms: f64,
    pub encoder_ms: f64,
    pub prefill_ms: f64,
    pub decode_ms: f64,
    pub total_ms: f64,
}

pub struct Engine {
    pub gpu: Gpu,
    pub tokenizer: Tokenizer,
    pub mel: WhisperMel,
    kernels: Kernels,
    bufs: Buffers,
    binds: Binds,
    arena: ParamsArena,
    enc_mats: Vec<EncMats>,
    enc_aux_meta: Vec<EncAux>,
    enc_aux_top: EncAuxTop,
    dec_mats: Vec<DecMats>,
    dec_aux_meta: Vec<DecAux>,
    dec_top: DecAuxTop,
    enc_proj1: MatInfo,
    enc_proj2: MatInfo,
    lm_head: MatInfo,
    pub load_elapsed_ms: f64,
    embed_scale: f32,
    embed_zp: f32,
    conv_meta: ConvMeta,
    prompt_before: Vec<u32>,
    prompt_after: Vec<u32>,
    audio_pad_id: u32,
    audio_token_id: u32,
    asr_text_id: u32,
    eos_ids: [u32; 2],
}

#[derive(Clone, Copy)]
struct EncAuxTop {
    ln_post_w: u32,
    ln_post_b: u32,
    proj1_bias: u32,
    proj2_bias: u32,
    pos_off: u32,
}

#[derive(Clone, Copy)]
struct DecAuxTop {
    final_norm: u32,
    inv_freq: u32,
}

fn parse_model_dir(model_dir: &Path) -> Result<()> {
    for f in [
        "conv_frontend.onnx",
        "encoder.int8.onnx",
        "decoder.int8.onnx",
    ] {
        ensure!(
            model_dir.join(f).is_file(),
            "missing model file {}",
            model_dir.join(f).display()
        );
    }
    ensure!(
        model_dir.join("tokenizer").is_dir(),
        "missing tokenizer directory"
    );
    Ok(())
}

impl Engine {
    pub fn load(model_dir: &Path) -> Result<Self> {
        let t_start = Instant::now();
        parse_model_dir(model_dir)?;
        let gpu = Gpu::new_dx12().context("init DX12 GPU")?;
        let mel = WhisperMel::new();
        let mut tokenizer = Tokenizer::load(&model_dir.join("tokenizer"))?;

        let prompt_before = tokenizer
            .encode("<|im_start|>system\n<|im_end|>\n<|im_start|>user\n<|audio_start|>")?;
        let prompt_after = tokenizer.encode("<|audio_end|><|im_end|>\n<|im_start|>assistant\n")?;
        let audio_pad_id = tokenizer.require_token("<|audio_pad|>")?;
        let audio_token_id = tokenizer.require_token("<|audio_pad|>")?;
        let asr_text_id = tokenizer.require_token("<asr_text>")?;
        let eos_ids = [
            tokenizer.require_token("<|im_end|>")?,
            tokenizer.require_token("<|endoftext|>")?,
        ];

        // -------- load conv frontend weights --------
        let conv_onnx = OnnxFile::open(&model_dir.join("conv_frontend.onnx"))?;
        let mut conv_file = conv_onnx.open_file()?;
        let cw1 = conv_onnx.read_f32("audio_tower.conv2d1.weight", &mut conv_file)?;
        let cb1 = conv_onnx.read_f32("audio_tower.conv2d1.bias", &mut conv_file)?;
        let cw2 = conv_onnx.read_f32("audio_tower.conv2d2.weight", &mut conv_file)?;
        let cb2 = conv_onnx.read_f32("audio_tower.conv2d2.bias", &mut conv_file)?;
        let cw3 = conv_onnx.read_f32("audio_tower.conv2d3.weight", &mut conv_file)?;
        let cb3 = conv_onnx.read_f32("audio_tower.conv2d3.bias", &mut conv_file)?;
        ensure!(
            cw1.len() == 480 * 9 && cb1.len() == 480,
            "conv1 shape mismatch"
        );
        ensure!(
            cw2.len() == 480 * 4320 && cb2.len() == 480,
            "conv2 shape mismatch"
        );
        ensure!(
            cw3.len() == 480 * 4320 && cb3.len() == 480,
            "conv3 shape mismatch"
        );
        // conv_out weight: find MatMul node's second input
        let mm_node = conv_onnx
            .nodes
            .iter()
            .find(|n| n.op_type == "MatMul")
            .ok_or_else(|| anyhow!("conv_frontend: MatMul node not found"))?;
        let w4_name = mm_node
            .inputs
            .get(1)
            .ok_or_else(|| anyhow!("conv_frontend MatMul missing weight input"))?;
        let w4_t = conv_onnx.tensor(w4_name)?;
        ensure!(
            w4_t.dims == vec![7680, 896],
            "conv_out weight dims {:?}",
            w4_t.dims
        );
        let cw4_raw = conv_onnx.read_f32(w4_name, &mut conv_file)?;
        let cw4 = transpose_f32(&cw4_raw, 7680, 896); // -> [896, 7680]
        drop(cw4_raw);

        // -------- load encoder --------
        let enc_onnx = OnnxFile::open(&model_dir.join("encoder.int8.onnx"))?;
        let mut enc_file = enc_onnx.open_file()?;
        let enc_mm: Vec<&onnx::NodeRef> = enc_onnx
            .nodes
            .iter()
            .filter(|n| n.op_type == "MatMulInteger")
            .collect();
        ensure!(
            enc_mm.len() == 18 * 6 + 2,
            "encoder MatMulInteger count {}",
            enc_mm.len()
        );
        let mut pb = PackBuilder::new();
        let mut enc_mats = Vec::with_capacity(ENC_LAYERS);
        let mut enc_aux: Vec<f32> = Vec::new();
        let mut enc_aux_meta = Vec::with_capacity(ENC_LAYERS);
        for l in 0..ENC_LAYERS {
            let base = l * 6;
            // qkv combined (rows q, k, v)
            let qkv_w0 = pb.weights.len() as u32;
            let qkv_r0 = pb.scales.len() as u32;
            for j in 0..3 {
                let wname = enc_mm[base + j]
                    .inputs
                    .get(1)
                    .ok_or_else(|| anyhow!("encoder Mm missing weight"))?;
                pb.pack_matrix(&enc_onnx, &mut enc_file, wname, ENC_DIM, ENC_DIM, true)?;
            }
            let qkv = MatInfo {
                w_off: qkv_w0,
                row_off: qkv_r0,
                n: (3 * ENC_DIM) as u32,
                k: ENC_DIM as u32,
            };
            let out_w = enc_mm[base + 3]
                .inputs
                .get(1)
                .ok_or_else(|| anyhow!("encoder Mm missing weight"))?;
            let out_proj =
                pb.pack_matrix(&enc_onnx, &mut enc_file, out_w, ENC_DIM, ENC_DIM, true)?;
            let fc1_w = enc_mm[base + 4]
                .inputs
                .get(1)
                .ok_or_else(|| anyhow!("encoder Mm missing weight"))?;
            let fc1 = pb.pack_matrix(&enc_onnx, &mut enc_file, fc1_w, ENC_DIM, ENC_FFN, true)?;
            let fc2_w = enc_mm[base + 5]
                .inputs
                .get(1)
                .ok_or_else(|| anyhow!("encoder Mm missing weight"))?;
            let fc2 = pb.pack_matrix(&enc_onnx, &mut enc_file, fc2_w, ENC_FFN, ENC_DIM, true)?;
            enc_mats.push(EncMats {
                qkv,
                out_proj,
                fc1,
                fc2,
            });

            let p = format!("backend.audio_tower.layers.{l}");
            let attn_ln_w = push_f32(
                &mut enc_aux,
                &enc_onnx.read_f32(&format!("{p}.self_attn_layer_norm.weight"), &mut enc_file)?,
            );
            let attn_ln_b = push_f32(
                &mut enc_aux,
                &enc_onnx.read_f32(&format!("{p}.self_attn_layer_norm.bias"), &mut enc_file)?,
            );
            let final_ln_w = push_f32(
                &mut enc_aux,
                &enc_onnx.read_f32(&format!("{p}.final_layer_norm.weight"), &mut enc_file)?,
            );
            let final_ln_b = push_f32(
                &mut enc_aux,
                &enc_onnx.read_f32(&format!("{p}.final_layer_norm.bias"), &mut enc_file)?,
            );
            let mut qkv_bias = Vec::with_capacity(3 * ENC_DIM);
            for proj in ["q_proj", "k_proj", "v_proj"] {
                qkv_bias.extend_from_slice(
                    &enc_onnx.read_f32(&format!("{p}.self_attn.{proj}.bias"), &mut enc_file)?,
                );
            }
            let qkv_bias = push_f32(&mut enc_aux, &qkv_bias);
            let out_bias = push_f32(
                &mut enc_aux,
                &enc_onnx.read_f32(&format!("{p}.self_attn.out_proj.bias"), &mut enc_file)?,
            );
            let fc1_bias = push_f32(
                &mut enc_aux,
                &enc_onnx.read_f32(&format!("{p}.fc1.bias"), &mut enc_file)?,
            );
            let fc2_bias = push_f32(
                &mut enc_aux,
                &enc_onnx.read_f32(&format!("{p}.fc2.bias"), &mut enc_file)?,
            );
            enc_aux_meta.push(EncAux {
                attn_ln_w,
                attn_ln_b,
                final_ln_w,
                final_ln_b,
                qkv_bias,
                out_bias,
                fc1_bias,
                fc2_bias,
            });
        }
        let proj1_w = enc_mm[108]
            .inputs
            .get(1)
            .ok_or_else(|| anyhow!("encoder Mm missing weight"))?;
        let proj1 = pb.pack_matrix(&enc_onnx, &mut enc_file, proj1_w, ENC_DIM, ENC_DIM, true)?;
        let proj2_w = enc_mm[109]
            .inputs
            .get(1)
            .ok_or_else(|| anyhow!("encoder Mm missing weight"))?;
        let proj2 = pb.pack_matrix(&enc_onnx, &mut enc_file, proj2_w, ENC_DIM, AUDIO_DIM, true)?;
        let ln_post_w = push_f32(
            &mut enc_aux,
            &enc_onnx.read_f32("backend.audio_tower.ln_post.weight", &mut enc_file)?,
        );
        let ln_post_b = push_f32(
            &mut enc_aux,
            &enc_onnx.read_f32("backend.audio_tower.ln_post.bias", &mut enc_file)?,
        );
        let proj1_bias = push_f32(
            &mut enc_aux,
            &enc_onnx.read_f32("backend.audio_tower.proj1.bias", &mut enc_file)?,
        );
        let proj2_bias = push_f32(
            &mut enc_aux,
            &enc_onnx.read_f32("backend.audio_tower.proj2.bias", &mut enc_file)?,
        );
        let mut pos_name = None;
        for (name, t) in &enc_onnx.tensors {
            if t.dims == vec![1500, 896] && t.dtype == onnx::DT_FLOAT {
                pos_name = Some(name.clone());
                break;
            }
        }
        let pos_name = pos_name
            .ok_or_else(|| anyhow!("encoder positional embedding tensor [1500,896] not found"))?;
        let pos_full = enc_onnx.read_f32(&pos_name, &mut enc_file)?;
        ensure!(pos_full.len() == 1500 * 896, "pos emb size");
        let pos_off = push_f32(&mut enc_aux, &pos_full[..13 * 896]);
        let enc_aux_top = EncAuxTop {
            ln_post_w,
            ln_post_b,
            proj1_bias,
            proj2_bias,
            pos_off,
        };
        drop(pos_full);

        // We also keep proj1/proj2 matrices; store them in the last slot by extending a
        // separate vector is unnecessary: pack them right after the layer matrices and
        // record in dedicated fields on Engine via EncTopMats.
        // -------- load decoder --------
        let dec_onnx = OnnxFile::open(&model_dir.join("decoder.int8.onnx"))?;
        let mut dec_file = dec_onnx.open_file()?;
        let dec_mm: Vec<&onnx::NodeRef> = dec_onnx
            .nodes
            .iter()
            .filter(|n| n.op_type == "MatMulInteger")
            .collect();
        ensure!(
            dec_mm.len() == DEC_LAYERS * 7 + 1,
            "decoder MatMulInteger count {}",
            dec_mm.len()
        );
        let mut dpb = PackBuilder::new();
        let mut dec_mats = Vec::with_capacity(DEC_LAYERS);
        for l in 0..DEC_LAYERS {
            let base = l * 7;
            // qkv combined
            let qkv_w0 = dpb.weights.len() as u32;
            let qkv_r0 = dpb.scales.len() as u32;
            let dims = [(1024usize, 2048usize), (1024, 1024), (1024, 1024)];
            for (j, &(ki, no)) in dims.iter().enumerate() {
                let wname = dec_mm[base + j]
                    .inputs
                    .get(1)
                    .ok_or_else(|| anyhow!("decoder Mm missing weight"))?;
                dpb.pack_matrix(&dec_onnx, &mut dec_file, wname, ki, no, false)?;
            }
            let qkv = MatInfo {
                w_off: qkv_w0,
                row_off: qkv_r0,
                n: 4096,
                k: 1024,
            };
            let o_w = dec_mm[base + 3]
                .inputs
                .get(1)
                .ok_or_else(|| anyhow!("decoder Mm missing weight"))?;
            let o = dpb.pack_matrix(&dec_onnx, &mut dec_file, o_w, 2048, 1024, false)?;
            // gate + up combined
            let gu_w0 = dpb.weights.len() as u32;
            let gu_r0 = dpb.scales.len() as u32;
            for j in 4..6 {
                let wname = dec_mm[base + j]
                    .inputs
                    .get(1)
                    .ok_or_else(|| anyhow!("decoder Mm missing weight"))?;
                dpb.pack_matrix(&dec_onnx, &mut dec_file, wname, 1024, 3072, false)?;
            }
            let gate_up = MatInfo {
                w_off: gu_w0,
                row_off: gu_r0,
                n: 6144,
                k: 1024,
            };
            let d_w = dec_mm[base + 6]
                .inputs
                .get(1)
                .ok_or_else(|| anyhow!("decoder Mm missing weight"))?;
            let down = dpb.pack_matrix(&dec_onnx, &mut dec_file, d_w, 3072, 1024, false)?;
            dec_mats.push(DecMats {
                qkv,
                o,
                gate_up,
                down,
            });
        }
        let lm_w = dec_mm[DEC_LAYERS * 7]
            .inputs
            .get(1)
            .ok_or_else(|| anyhow!("decoder Mm missing lm_head weight"))?;
        let lm_head = dpb.pack_matrix(&dec_onnx, &mut dec_file, lm_w, 1024, VOCAB, false)?;

        let mut dec_aux: Vec<f32> = Vec::new();
        let mut dec_aux_meta = Vec::with_capacity(DEC_LAYERS);
        for l in 0..DEC_LAYERS {
            let p = format!("thinker.model.layers.{l}");
            let input_ln = push_f32(
                &mut dec_aux,
                &dec_onnx.read_f32(&format!("{p}.input_layernorm.weight"), &mut dec_file)?,
            );
            let q_norm = push_f32(
                &mut dec_aux,
                &dec_onnx.read_f32(&format!("{p}.self_attn.q_norm.weight"), &mut dec_file)?,
            );
            let k_norm = push_f32(
                &mut dec_aux,
                &dec_onnx.read_f32(&format!("{p}.self_attn.k_norm.weight"), &mut dec_file)?,
            );
            let post_ln = push_f32(
                &mut dec_aux,
                &dec_onnx.read_f32(
                    &format!("{p}.post_attention_layernorm.weight"),
                    &mut dec_file,
                )?,
            );
            dec_aux_meta.push(DecAux {
                input_ln,
                q_norm,
                k_norm,
                post_ln,
            });
        }
        let final_norm = push_f32(
            &mut dec_aux,
            &dec_onnx.read_f32("thinker.model.norm.weight", &mut dec_file)?,
        );
        dec_onnx
            .tensor("/rope_fallback/Constant_output_0")
            .ok()
            .and_then(|t| (t.dims == vec![64]).then_some(()))
            .ok_or_else(|| anyhow!("decoder inv_freq constant not found"))?;
        ();
        let inv_freq = dec_onnx.read_f32("/rope_fallback/Constant_output_0", &mut dec_file)?;
        ensure!(inv_freq.len() == 64, "inv_freq len {}", inv_freq.len());
        let inv_off = push_f32(&mut dec_aux, &inv_freq);
        let dec_top = DecAuxTop {
            final_norm,
            inv_freq: inv_off,
        };

        // embed table
        let embed_t = dec_onnx.tensor("thinker.model.embed_tokens.weight_quantized")?;
        ensure!(
            embed_t.dims == vec![VOCAB as u64, 1024],
            "embed dims {:?}",
            embed_t.dims
        );
        let embed_raw = onnx::read_raw_tensor(embed_t, &mut dec_file)?;
        ensure!(embed_raw.len() == VOCAB * 1024, "embed raw len");
        let embed_scale = read_scalar_f32(
            &dec_onnx,
            &mut dec_file,
            "thinker.model.embed_tokens.weight_scale",
        )?;
        let embed_zp_vals = read_int_values(
            &dec_onnx,
            &mut dec_file,
            "thinker.model.embed_tokens.weight_zero_point",
        )?;
        ensure!(embed_zp_vals.len() == 1, "embed zp len");
        let embed_zp = embed_zp_vals[0] as f32;

        // -------- create GPU buffers & upload weights --------
        let enc_w = gpu.buffer(
            "enc_w",
            (pb.weights.len() * 4) as u64,
            wgpu::BufferUsages::empty(),
        );
        gpu.queue
            .write_buffer(&enc_w, 0, bytemuck::cast_slice(&pb.weights));
        let enc_scale = gpu.buffer(
            "enc_scale",
            (pb.scales.len() * 4) as u64,
            wgpu::BufferUsages::empty(),
        );
        gpu.queue
            .write_buffer(&enc_scale, 0, bytemuck::cast_slice(&pb.scales));
        let enc_zp = gpu.buffer(
            "enc_zp",
            (pb.zps.len() * 4) as u64,
            wgpu::BufferUsages::empty(),
        );
        gpu.queue
            .write_buffer(&enc_zp, 0, bytemuck::cast_slice(&pb.zps));
        let enc_aux_buf = gpu.buffer(
            "enc_aux",
            (enc_aux.len() * 4) as u64,
            wgpu::BufferUsages::empty(),
        );
        gpu.queue
            .write_buffer(&enc_aux_buf, 0, bytemuck::cast_slice(&enc_aux));
        drop(pb);
        drop(enc_aux);

        let dec_w = gpu.buffer(
            "dec_w",
            (dpb.weights.len() * 4) as u64,
            wgpu::BufferUsages::empty(),
        );
        gpu.queue
            .write_buffer(&dec_w, 0, bytemuck::cast_slice(&dpb.weights));
        let dec_scale = gpu.buffer(
            "dec_scale",
            (dpb.scales.len() * 4) as u64,
            wgpu::BufferUsages::empty(),
        );
        gpu.queue
            .write_buffer(&dec_scale, 0, bytemuck::cast_slice(&dpb.scales));
        let dec_zp = gpu.buffer(
            "dec_zp",
            (dpb.zps.len() * 4) as u64,
            wgpu::BufferUsages::empty(),
        );
        gpu.queue
            .write_buffer(&dec_zp, 0, bytemuck::cast_slice(&dpb.zps));
        let dec_aux_buf = gpu.buffer(
            "dec_aux",
            (dec_aux.len() * 4) as u64,
            wgpu::BufferUsages::empty(),
        );
        gpu.queue
            .write_buffer(&dec_aux_buf, 0, bytemuck::cast_slice(&dec_aux));
        drop(dpb);
        drop(dec_aux);
        let embed_q = gpu.buffer(
            "embed_q",
            embed_raw.len() as u64,
            wgpu::BufferUsages::empty(),
        );
        gpu.queue.write_buffer(&embed_q, 0, &embed_raw);
        drop(embed_raw);

        // small GPU buffers
        let params = gpu.uniform_arena(512 * 1024);
        let qmeta = gpu.buffer(
            "qmeta",
            (QSTRIDE * QMETA_SLOTS * 4) as u64,
            wgpu::BufferUsages::empty(),
        );
        let ids = gpu.buffer("ids", (MAX_SEQ * 4) as u64, wgpu::BufferUsages::empty());
        let kv_bytes = (DEC_LAYERS * MAX_SEQ * KV_HEADS * HEAD_DIM * 4) as u64;
        let k_cache = gpu.buffer("k_cache", kv_bytes, wgpu::BufferUsages::empty());
        let v_cache = gpu.buffer("v_cache", kv_bytes, wgpu::BufferUsages::empty());

        // conv buffers
        let conv_in = gpu.buffer(
            "conv_in",
            (MAX_CONV_CHUNKS * 128 * 100 * 4) as u64,
            wgpu::BufferUsages::empty(),
        );
        let col_buf = gpu.buffer(
            "col_buf",
            (4320 * 800 * 4) as u64,
            wgpu::BufferUsages::empty(),
        );
        let y_a = gpu.buffer("y_a", (480 * 3200 * 4) as u64, wgpu::BufferUsages::empty());
        let y_b = gpu.buffer("y_b", (480 * 800 * 4) as u64, wgpu::BufferUsages::empty());
        let y_c = gpu.buffer("y_c", (480 * 208 * 4) as u64, wgpu::BufferUsages::empty());
        let y_d = gpu.buffer("y_d", (896 * 13 * 4) as u64, wgpu::BufferUsages::empty());
        let conv_w1 = gpu.buffer_with_init(
            "conv_w1",
            bytemuck::cast_slice(&cw1),
            wgpu::BufferUsages::empty(),
        );
        let conv_b1 = gpu.buffer_with_init(
            "conv_b1",
            bytemuck::cast_slice(&cb1),
            wgpu::BufferUsages::empty(),
        );
        let conv_w2 = gpu.buffer_with_init(
            "conv_w2",
            bytemuck::cast_slice(&cw2),
            wgpu::BufferUsages::empty(),
        );
        let conv_b2 = gpu.buffer_with_init(
            "conv_b2",
            bytemuck::cast_slice(&cb2),
            wgpu::BufferUsages::empty(),
        );
        let conv_w3 = gpu.buffer_with_init(
            "conv_w3",
            bytemuck::cast_slice(&cw3),
            wgpu::BufferUsages::empty(),
        );
        let conv_b3 = gpu.buffer_with_init(
            "conv_b3",
            bytemuck::cast_slice(&cb3),
            wgpu::BufferUsages::empty(),
        );
        let conv_w4 = gpu.buffer(
            "conv_w4",
            (cw4.len() * 4) as u64,
            wgpu::BufferUsages::empty(),
        );
        gpu.queue
            .write_buffer(&conv_w4, 0, bytemuck::cast_slice(&cw4));
        let conv_meta = ConvMeta {
            w1: cw1.len(),
            w2: cw2.len(),
            w3: cw3.len(),
            w4: cw4.len(),
        };
        drop((cw1, cb1, cw2, cb2, cw3, cb3, cw4));

        // activation buffers
        let mk = |label: &str, bytes: u64| gpu.buffer(label, bytes, wgpu::BufferUsages::empty());
        let enc_conv = mk("enc_conv", (MAX_AUDIO_TOK * ENC_DIM * 4) as u64);
        let enc_x = mk("enc_x", (MAX_AUDIO_TOK * ENC_DIM * 4) as u64);
        let enc_h = mk("enc_h", (MAX_AUDIO_TOK * ENC_DIM * 4) as u64);
        let enc_q8 = mk("enc_q8", (MAX_AUDIO_TOK * ENC_DIM) as u64);
        let enc_qkv = mk("enc_qkv", (MAX_AUDIO_TOK * 3 * ENC_DIM * 4) as u64);
        let enc_attn = mk("enc_attn", (MAX_AUDIO_TOK * ENC_DIM * 4) as u64);
        let enc_attn_q8 = mk("enc_attn_q8", (MAX_AUDIO_TOK * ENC_DIM) as u64);
        let enc_ffn = mk("enc_ffn", (MAX_AUDIO_TOK * ENC_FFN * 4) as u64);
        let enc_ffn_q8 = mk("enc_ffn_q8", (MAX_AUDIO_TOK * ENC_FFN) as u64);
        let enc_tmp = mk("enc_tmp", (MAX_AUDIO_TOK * ENC_DIM * 4) as u64);
        let enc_tmp_q8 = mk("enc_tmp_q8", (MAX_AUDIO_TOK * ENC_DIM) as u64);
        let audio_feat = mk("audio_feat", (MAX_AUDIO_TOK * AUDIO_DIM * 4) as u64);
        let rowmax = mk("rowmax", (MAX_AUDIO_TOK * 4) as u64);
        let dec_x = mk("dec_x", (MAX_SEQ * DEC_DIM * 4) as u64);
        let dec_h = mk("dec_h", (MAX_SEQ * DEC_DIM * 4) as u64);
        let dec_q8 = mk("dec_q8", (MAX_SEQ * DEC_DIM) as u64);
        let dec_qkv = mk("dec_qkv", (MAX_SEQ * 4096 * 4) as u64);
        let dec_q_rot = mk("dec_q_rot", (MAX_SEQ * 2048 * 4) as u64);
        let dec_attn = mk("dec_attn", (MAX_SEQ * 2048 * 4) as u64);
        let dec_attn_q8 = mk("dec_attn_q8", (MAX_SEQ * 2048) as u64);
        let dec_gate_up = mk("dec_gate_up", (MAX_SEQ * 6144 * 4) as u64);
        let dec_act = mk("dec_act", (MAX_SEQ * 3072 * 4) as u64);
        let dec_act_q8 = mk("dec_act_q8", (MAX_SEQ * 3072) as u64);
        let logits = mk("logits", (VOCAB * 4) as u64);
        let logits_staging = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("logits-staging"),
            size: (VOCAB * 4) as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // -------- pipelines --------
        let m_gemm = gpu.shader("gemm_u8", wgsl::GEMM_U8);
        let gemm_specs = [
            BindSpec::Storage { read_only: true },
            BindSpec::Storage { read_only: true },
            BindSpec::Storage { read_only: true },
            BindSpec::Storage { read_only: true },
            BindSpec::Storage { read_only: true },
            BindSpec::Storage { read_only: false },
            BindSpec::Storage { read_only: true },
            BindSpec::UniformDynamic {
                min_size: std::mem::size_of::<GemmParams>(),
            },
        ];
        let gemm_vec = gpu.kernel(&m_gemm, "gemm_vec", &gemm_specs)?;
        let gemm_batch = gpu.kernel(&m_gemm, "gemm_batch8", &gemm_specs)?;

        let m_quant = gpu.shader("quant_u8", wgsl::QUANT_U8);
        let quant = gpu.kernel(
            &m_quant,
            "quant_u8",
            &[
                BindSpec::Storage { read_only: true },
                BindSpec::Storage { read_only: false },
                BindSpec::Storage { read_only: false },
                BindSpec::UniformDynamic {
                    min_size: std::mem::size_of::<QuantParams>(),
                },
            ],
        )?;
        let m_norm = gpu.shader("norm_rows", wgsl::NORM_ROWS);
        let norm_specs = [
            BindSpec::Storage { read_only: true },
            BindSpec::Storage { read_only: true },
            BindSpec::Storage { read_only: false },
            BindSpec::UniformDynamic {
                min_size: std::mem::size_of::<NormParams>(),
            },
        ];
        let ln = gpu.kernel(&m_norm, "layernorm_rows", &norm_specs)?;
        let rmsnorm = gpu.kernel(&m_norm, "rmsnorm_rows", &norm_specs)?;

        let m_qrope = gpu.shader("q_rope", wgsl::Q_ROPE);
        let q_rope = gpu.kernel(
            &m_qrope,
            "q_norm_rope",
            &[
                BindSpec::Storage { read_only: true },
                BindSpec::Storage { read_only: true },
                BindSpec::Storage { read_only: false },
                BindSpec::UniformDynamic {
                    min_size: std::mem::size_of::<RopeParams>(),
                },
            ],
        )?;
        let m_krope = gpu.shader("k_rope", wgsl::K_ROPE_CACHE);
        let k_rope = gpu.kernel(
            &m_krope,
            "k_rope_cache",
            &[
                BindSpec::Storage { read_only: true },
                BindSpec::Storage { read_only: true },
                BindSpec::Storage { read_only: false },
                BindSpec::Storage { read_only: false },
                BindSpec::UniformDynamic {
                    min_size: std::mem::size_of::<KRopeParams>(),
                },
            ],
        )?;
        let m_dattn = gpu.shader("dec_attn", wgsl::DEC_ATTN);
        let dec_attn_k = gpu.kernel(
            &m_dattn,
            "dec_attn",
            &[
                BindSpec::Storage { read_only: true },
                BindSpec::Storage { read_only: true },
                BindSpec::Storage { read_only: true },
                BindSpec::Storage { read_only: false },
                BindSpec::UniformDynamic {
                    min_size: std::mem::size_of::<DecAttnParams>(),
                },
            ],
        )?;
        let m_eattn = gpu.shader("enc_attn", wgsl::ENC_ATTN);
        let enc_attn_k = gpu.kernel(
            &m_eattn,
            "enc_attn",
            &[
                BindSpec::Storage { read_only: true },
                BindSpec::Storage { read_only: false },
                BindSpec::UniformDynamic {
                    min_size: std::mem::size_of::<EncAttnParams>(),
                },
            ],
        )?;
        let m_embed = gpu.shader("embed", wgsl::EMBED_INJECT);
        let embed_k = gpu.kernel(
            &m_embed,
            "embed_inject",
            &[
                BindSpec::Storage { read_only: true },
                BindSpec::Storage { read_only: true },
                BindSpec::Storage { read_only: true },
                BindSpec::Storage { read_only: false },
                BindSpec::UniformDynamic {
                    min_size: std::mem::size_of::<EmbedParams>(),
                },
            ],
        )?;
        let m_silu = gpu.shader("silu", wgsl::SILU_MUL);
        let silu_k = gpu.kernel(
            &m_silu,
            "silu_mul",
            &[
                BindSpec::Storage { read_only: true },
                BindSpec::Storage { read_only: false },
                BindSpec::UniformDynamic {
                    min_size: std::mem::size_of::<SiluParams>(),
                },
            ],
        )?;
        let m_init = gpu.shader("enc_init", wgsl::ENC_INIT);
        let enc_init_k = gpu.kernel(
            &m_init,
            "enc_init",
            &[
                BindSpec::Storage { read_only: true },
                BindSpec::Storage { read_only: true },
                BindSpec::Storage { read_only: false },
                BindSpec::UniformDynamic {
                    min_size: std::mem::size_of::<EncInitParams>(),
                },
            ],
        )?;
        let m_abs = gpu.shader("row_absmax", wgsl::ROW_ABSMAX);
        let row_absmax_k = gpu.kernel(
            &m_abs,
            "row_absmax",
            &[
                BindSpec::Storage { read_only: true },
                BindSpec::Storage { read_only: false },
                BindSpec::UniformDynamic {
                    min_size: std::mem::size_of::<AbsMaxParams>(),
                },
            ],
        )?;
        let m_im2 = gpu.shader("im2col", wgsl::IM2COL);
        let im2col_k = gpu.kernel(
            &m_im2,
            "im2col",
            &[
                BindSpec::Storage { read_only: true },
                BindSpec::Storage { read_only: false },
                BindSpec::UniformDynamic {
                    min_size: std::mem::size_of::<Im2ColParams>(),
                },
            ],
        )?;
        let m_gf32 = gpu.shader("gemm_f32", wgsl::GEMM_F32);
        let gemm_f32_k = gpu.kernel(
            &m_gf32,
            "gemm_f32",
            &[
                BindSpec::Storage { read_only: true },
                BindSpec::Storage { read_only: true },
                BindSpec::Storage { read_only: false },
                BindSpec::Storage { read_only: true },
                BindSpec::UniformDynamic {
                    min_size: std::mem::size_of::<GemmF32Params>(),
                },
            ],
        )?;
        let m_tr = gpu.shader("transpose_store", wgsl::TRANSPOSE_STORE);
        let transpose_k = gpu.kernel(
            &m_tr,
            "transpose_store",
            &[
                BindSpec::Storage { read_only: true },
                BindSpec::Storage { read_only: false },
                BindSpec::UniformDynamic {
                    min_size: std::mem::size_of::<TransposeParams>(),
                },
            ],
        )?;

        let kernels = Kernels {
            gemm_vec,
            gemm_batch,
            quant,
            ln,
            rmsnorm,
            q_rope,
            k_rope,
            dec_attn: dec_attn_k,
            enc_attn: enc_attn_k,
            embed: embed_k,
            silu: silu_k,
            enc_init: enc_init_k,
            row_absmax: row_absmax_k,
            im2col: im2col_k,
            gemm_f32: gemm_f32_k,
            transpose: transpose_k,
        };

        // -------- bind groups --------
        let ub = || Res::Uniform(&params, crate::gpu::PARAM_BIND_SIZE);
        let mk_gemm = |label: &str,
                       acts: &wgpu::Buffer,
                       y: &wgpu::Buffer,
                       aux: &wgpu::Buffer,
                       wbuf: &wgpu::Buffer,
                       sbuf: &wgpu::Buffer,
                       zbuf: &wgpu::Buffer| {
            let res = [
                Res::Buf(wbuf),
                Res::Buf(sbuf),
                Res::Buf(zbuf),
                Res::Buf(acts),
                Res::Buf(&qmeta),
                Res::Buf(y),
                Res::Buf(aux),
                ub(),
            ];
            GemmBindPair {
                vec_bg: gpu.make_bind_group(&format!("{label}-vec"), &kernels.gemm_vec, &res),
                batch_bg: gpu.make_bind_group(&format!("{label}-batch"), &kernels.gemm_batch, &res),
            }
        };
        let enc_qkv_b = mk_gemm(
            "enc_qkv",
            &enc_q8,
            &enc_qkv,
            &enc_aux_buf,
            &enc_w,
            &enc_scale,
            &enc_zp,
        );
        let enc_out_b = mk_gemm(
            "enc_out",
            &enc_attn_q8,
            &enc_x,
            &enc_aux_buf,
            &enc_w,
            &enc_scale,
            &enc_zp,
        );
        let enc_fc1_b = mk_gemm(
            "enc_fc1",
            &enc_q8,
            &enc_ffn,
            &enc_aux_buf,
            &enc_w,
            &enc_scale,
            &enc_zp,
        );
        let enc_fc2_b = mk_gemm(
            "enc_fc2",
            &enc_ffn_q8,
            &enc_x,
            &enc_aux_buf,
            &enc_w,
            &enc_scale,
            &enc_zp,
        );
        let enc_proj1_b = mk_gemm(
            "enc_proj1",
            &enc_q8,
            &enc_tmp,
            &enc_aux_buf,
            &enc_w,
            &enc_scale,
            &enc_zp,
        );
        let enc_proj2_b = mk_gemm(
            "enc_proj2",
            &enc_tmp_q8,
            &audio_feat,
            &enc_aux_buf,
            &enc_w,
            &enc_scale,
            &enc_zp,
        );

        let dec_qkv_b = mk_gemm(
            "dec_qkv",
            &dec_q8,
            &dec_qkv,
            &dec_aux_buf,
            &dec_w,
            &dec_scale,
            &dec_zp,
        );
        let dec_o_b = mk_gemm(
            "dec_o",
            &dec_attn_q8,
            &dec_x,
            &dec_aux_buf,
            &dec_w,
            &dec_scale,
            &dec_zp,
        );
        let dec_gu_b = mk_gemm(
            "dec_gu",
            &dec_q8,
            &dec_gate_up,
            &dec_aux_buf,
            &dec_w,
            &dec_scale,
            &dec_zp,
        );
        let dec_down_b = mk_gemm(
            "dec_down",
            &dec_act_q8,
            &dec_x,
            &dec_aux_buf,
            &dec_w,
            &dec_scale,
            &dec_zp,
        );
        let dec_lm_b = gpu.make_bind_group(
            "dec_lm",
            &kernels.gemm_vec,
            &[
                Res::Buf(&dec_w),
                Res::Buf(&dec_scale),
                Res::Buf(&dec_zp),
                Res::Buf(&dec_q8),
                Res::Buf(&qmeta),
                Res::Buf(&logits),
                Res::Buf(&dec_aux_buf),
                ub(),
            ],
        );

        let q_bg = |label: &str, x: &wgpu::Buffer, q: &wgpu::Buffer| {
            gpu.make_bind_group(
                label,
                &kernels.quant,
                &[Res::Buf(x), Res::Buf(q), Res::Buf(&qmeta), ub()],
            )
        };
        let enc_q_ln1 = q_bg("enc_q_ln", &enc_h, &enc_q8);
        let enc_q_attn = q_bg("enc_q_attn", &enc_attn, &enc_attn_q8);
        let enc_q_ffn = q_bg("enc_q_ffn", &enc_ffn, &enc_ffn_q8);
        let enc_q_tmp = q_bg("enc_q_tmp", &enc_tmp, &enc_tmp_q8);
        let dec_q_h = q_bg("dec_q_h", &dec_h, &dec_q8);
        let dec_q_attn = q_bg("dec_q_attn", &dec_attn, &dec_attn_q8);
        let dec_q_act = q_bg("dec_q_act", &dec_act, &dec_act_q8);

        let enc_ln = gpu.make_bind_group(
            "enc_ln",
            &kernels.ln,
            &[
                Res::Buf(&enc_x),
                Res::Buf(&enc_aux_buf),
                Res::Buf(&enc_h),
                ub(),
            ],
        );
        let dec_rmsnorm = gpu.make_bind_group(
            "dec_rmsnorm",
            &kernels.rmsnorm,
            &[
                Res::Buf(&dec_x),
                Res::Buf(&dec_aux_buf),
                Res::Buf(&dec_h),
                ub(),
            ],
        );
        let enc_init = gpu.make_bind_group(
            "enc_init",
            &kernels.enc_init,
            &[
                Res::Buf(&enc_conv),
                Res::Buf(&enc_aux_buf),
                Res::Buf(&enc_x),
                ub(),
            ],
        );
        let enc_attn_bg = gpu.make_bind_group(
            "enc_attn",
            &kernels.enc_attn,
            &[Res::Buf(&enc_qkv), Res::Buf(&enc_attn), ub()],
        );
        let enc_rowmax = gpu.make_bind_group(
            "enc_rowmax",
            &kernels.row_absmax,
            &[Res::Buf(&audio_feat), Res::Buf(&rowmax), ub()],
        );
        let dec_q_rope_bg = gpu.make_bind_group(
            "dec_q_rope",
            &kernels.q_rope,
            &[
                Res::Buf(&dec_qkv),
                Res::Buf(&dec_aux_buf),
                Res::Buf(&dec_q_rot),
                ub(),
            ],
        );
        let dec_k_rope_bg = gpu.make_bind_group(
            "dec_k_rope",
            &kernels.k_rope,
            &[
                Res::Buf(&dec_qkv),
                Res::Buf(&dec_aux_buf),
                Res::Buf(&k_cache),
                Res::Buf(&v_cache),
                ub(),
            ],
        );
        let dec_attn_bg = gpu.make_bind_group(
            "dec_attn",
            &kernels.dec_attn,
            &[
                Res::Buf(&dec_q_rot),
                Res::Buf(&k_cache),
                Res::Buf(&v_cache),
                Res::Buf(&dec_attn),
                ub(),
            ],
        );
        let embed_bg = gpu.make_bind_group(
            "embed",
            &kernels.embed,
            &[
                Res::Buf(&embed_q),
                Res::Buf(&ids),
                Res::Buf(&audio_feat),
                Res::Buf(&dec_x),
                ub(),
            ],
        );
        let silu_bg = gpu.make_bind_group(
            "silu",
            &kernels.silu,
            &[Res::Buf(&dec_gate_up), Res::Buf(&dec_act), ub()],
        );
        let im2col_in_bg = gpu.make_bind_group(
            "im2col_in",
            &kernels.im2col,
            &[Res::Buf(&conv_in), Res::Buf(&col_buf), ub()],
        );
        let im2col_a_bg = gpu.make_bind_group(
            "im2col_a",
            &kernels.im2col,
            &[Res::Buf(&y_a), Res::Buf(&col_buf), ub()],
        );
        let im2col_b_bg = gpu.make_bind_group(
            "im2col_b",
            &kernels.im2col,
            &[Res::Buf(&y_b), Res::Buf(&col_buf), ub()],
        );
        let mk_conv_g = |label: &str,
                         w: &wgpu::Buffer,
                         x: &wgpu::Buffer,
                         y: &wgpu::Buffer,
                         bias: &wgpu::Buffer| {
            gpu.make_bind_group(
                label,
                &kernels.gemm_f32,
                &[Res::Buf(w), Res::Buf(x), Res::Buf(y), Res::Buf(bias), ub()],
            )
        };
        let conv_g1 = mk_conv_g("conv_g1", &conv_w1, &col_buf, &y_a, &conv_b1);
        let conv_g2 = mk_conv_g("conv_g2", &conv_w2, &col_buf, &y_b, &conv_b2);
        let conv_g3 = mk_conv_g("conv_g3", &conv_w3, &col_buf, &y_c, &conv_b3);
        let conv_g4 = mk_conv_g("conv_g4", &conv_w4, &y_c, &y_d, &conv_b1);
        let conv_store = gpu.make_bind_group(
            "conv_store",
            &kernels.transpose,
            &[Res::Buf(&y_d), Res::Buf(&enc_conv), ub()],
        );

        let binds = Binds {
            enc_qkv: enc_qkv_b,
            enc_out: enc_out_b,
            enc_fc1: enc_fc1_b,
            enc_fc2: enc_fc2_b,
            enc_proj1: enc_proj1_b,
            enc_proj2: enc_proj2_b,
            enc_q_ln1,
            enc_q_attn,
            enc_q_ffn,
            enc_q_tmp,
            enc_ln,
            enc_init,
            enc_attn: enc_attn_bg,
            enc_rowmax,
            dec_qkv: dec_qkv_b,
            dec_o: dec_o_b,
            dec_gate_up: dec_gu_b,
            dec_down: dec_down_b,
            dec_lm_vec: dec_lm_b,
            dec_q_h,
            dec_q_attn,
            dec_q_act,
            dec_rmsnorm,
            dec_q_rope: dec_q_rope_bg,
            dec_k_rope: dec_k_rope_bg,
            dec_attn: dec_attn_bg,
            embed: embed_bg,
            silu: silu_bg,
            im2col_in: im2col_in_bg,
            im2col_a: im2col_a_bg,
            im2col_b: im2col_b_bg,
            conv_g1,
            conv_g2,
            conv_g3,
            conv_g4,
            conv_store,
        };

        let bufs = Buffers {
            params,
            qmeta,
            ids,
            enc_w,
            enc_scale,
            enc_zp,
            enc_aux: enc_aux_buf,
            dec_w,
            dec_scale,
            dec_zp,
            dec_aux: dec_aux_buf,
            embed_q,
            k_cache,
            v_cache,
            enc_conv,
            enc_x,
            enc_h,
            enc_q8,
            enc_qkv,
            enc_attn,
            enc_attn_q8,
            enc_ffn,
            enc_ffn_q8,
            enc_tmp,
            enc_tmp_q8,
            audio_feat,
            rowmax,
            dec_x,
            dec_h,
            dec_q8,
            dec_qkv,
            dec_q_rot,
            dec_attn,
            dec_attn_q8,
            dec_gate_up,
            dec_act,
            dec_act_q8,
            logits,
            logits_staging,
            conv_in,
            col_buf,
            y_a,
            y_b,
            y_c,
            y_d,
            conv_w1,
            conv_b1,
            conv_w2,
            conv_b2,
            conv_w3,
            conv_b3,
            conv_w4,
        };

        let mut eng = Engine {
            gpu,
            tokenizer,
            mel,
            kernels,
            bufs,
            binds,
            arena: ParamsArena::new(512 * 1024),
            enc_mats,
            enc_aux_meta,
            enc_aux_top,
            dec_mats,
            dec_aux_meta,
            dec_top,
            enc_proj1: proj1,
            enc_proj2: proj2,
            lm_head,
            load_elapsed_ms: 0.0,
            embed_scale,
            embed_zp,
            conv_meta,
            prompt_before,
            prompt_after,
            audio_pad_id,
            audio_token_id,
            asr_text_id,
            eos_ids,
        };
        eng.enc_proj1 = proj1;
        eng.enc_proj2 = proj2;
        eng.load_elapsed_ms = t_start.elapsed().as_secs_f64() * 1000.0;
        Ok(eng)
    }

    pub fn adapter_info(&self) -> String {
        format!(
            "{:?} ({:?}, driver {})",
            self.gpu.info.name, self.gpu.info.backend, self.gpu.info.driver
        )
    }
}

include!("engine_run.rs");
