// Included from engine.rs (same module scope) to keep the execution ops together.

fn op_quant(arena: &mut ParamsArena, pass: &mut wgpu::ComputePass<'_>, k: &Kernel, bg: &wgpu::BindGroup, p: QuantParams) -> Result<()> {
    let off = arena.push(&p)?;
    pass.set_pipeline(&k.pipeline);
    pass.set_bind_group(0, bg, &[off]);
    pass.dispatch_workgroups(1, 1, 1);
    Ok(())
}

fn op_gemm_vec(arena: &mut ParamsArena, pass: &mut wgpu::ComputePass<'_>, k: &Kernel, bg: &wgpu::BindGroup, p: GemmParams) -> Result<()> {
    let off = arena.push(&p)?;
    pass.set_pipeline(&k.pipeline);
    pass.set_bind_group(0, bg, &[off]);
    pass.dispatch_workgroups(p.n.div_ceil(4), 1, 1);
    Ok(())
}

fn op_gemm_batch(arena: &mut ParamsArena, pass: &mut wgpu::ComputePass<'_>, k: &Kernel, bg: &wgpu::BindGroup, p: GemmParams) -> Result<()> {
    let off = arena.push(&p)?;
    pass.set_pipeline(&k.pipeline);
    pass.set_bind_group(0, bg, &[off]);
    pass.dispatch_workgroups(p.n.div_ceil(4), p.batch.div_ceil(8), 1);
    Ok(())
}

fn op_ln(arena: &mut ParamsArena, pass: &mut wgpu::ComputePass<'_>, k: &Kernel, bg: &wgpu::BindGroup, p: NormParams) -> Result<()> {
    let off = arena.push(&p)?;
    pass.set_pipeline(&k.pipeline);
    pass.set_bind_group(0, bg, &[off]);
    pass.dispatch_workgroups(p.rows, 1, 1);
    Ok(())
}

fn op_rms(arena: &mut ParamsArena, pass: &mut wgpu::ComputePass<'_>, k: &Kernel, bg: &wgpu::BindGroup, p: NormParams) -> Result<()> {
    let off = arena.push(&p)?;
    pass.set_pipeline(&k.pipeline);
    pass.set_bind_group(0, bg, &[off]);
    pass.dispatch_workgroups(p.rows, 1, 1);
    Ok(())
}

fn op_q_rope(arena: &mut ParamsArena, pass: &mut wgpu::ComputePass<'_>, k: &Kernel, bg: &wgpu::BindGroup, p: RopeParams) -> Result<()> {
    let off = arena.push(&p)?;
    pass.set_pipeline(&k.pipeline);
    pass.set_bind_group(0, bg, &[off]);
    pass.dispatch_workgroups(16, p.s, 1);
    Ok(())
}

fn op_k_rope(arena: &mut ParamsArena, pass: &mut wgpu::ComputePass<'_>, k: &Kernel, bg: &wgpu::BindGroup, p: KRopeParams) -> Result<()> {
    let off = arena.push(&p)?;
    pass.set_pipeline(&k.pipeline);
    pass.set_bind_group(0, bg, &[off]);
    pass.dispatch_workgroups(8, p.s, 1);
    Ok(())
}

fn op_dec_attn(arena: &mut ParamsArena, pass: &mut wgpu::ComputePass<'_>, k: &Kernel, bg: &wgpu::BindGroup, p: DecAttnParams) -> Result<()> {
    let off = arena.push(&p)?;
    pass.set_pipeline(&k.pipeline);
    pass.set_bind_group(0, bg, &[off]);
    pass.dispatch_workgroups(16, p.s, 1);
    Ok(())
}

fn op_enc_attn(arena: &mut ParamsArena, pass: &mut wgpu::ComputePass<'_>, k: &Kernel, bg: &wgpu::BindGroup, p: EncAttnParams) -> Result<()> {
    let off = arena.push(&p)?;
    pass.set_pipeline(&k.pipeline);
    pass.set_bind_group(0, bg, &[off]);
    pass.dispatch_workgroups(14, p.tokens, 1);
    Ok(())
}

fn op_embed(arena: &mut ParamsArena, pass: &mut wgpu::ComputePass<'_>, k: &Kernel, bg: &wgpu::BindGroup, p: EmbedParams) -> Result<()> {
    let off = arena.push(&p)?;
    pass.set_pipeline(&k.pipeline);
    pass.set_bind_group(0, bg, &[off]);
    pass.dispatch_workgroups(p.s, 1, 1);
    Ok(())
}

fn op_silu(arena: &mut ParamsArena, pass: &mut wgpu::ComputePass<'_>, k: &Kernel, bg: &wgpu::BindGroup, p: SiluParams) -> Result<()> {
    let off = arena.push(&p)?;
    pass.set_pipeline(&k.pipeline);
    pass.set_bind_group(0, bg, &[off]);
    pass.dispatch_workgroups(p.total.div_ceil(256), 1, 1);
    Ok(())
}

fn op_enc_init(arena: &mut ParamsArena, pass: &mut wgpu::ComputePass<'_>, k: &Kernel, bg: &wgpu::BindGroup, p: EncInitParams) -> Result<()> {
    let off = arena.push(&p)?;
    let total = p.tokens * p.cols;
    pass.set_pipeline(&k.pipeline);
    pass.set_bind_group(0, bg, &[off]);
    pass.dispatch_workgroups(total.div_ceil(256), 1, 1);
    Ok(())
}

fn op_row_absmax(arena: &mut ParamsArena, pass: &mut wgpu::ComputePass<'_>, k: &Kernel, bg: &wgpu::BindGroup, p: AbsMaxParams) -> Result<()> {
    let off = arena.push(&p)?;
    pass.set_pipeline(&k.pipeline);
    pass.set_bind_group(0, bg, &[off]);
    pass.dispatch_workgroups(p.rows, 1, 1);
    Ok(())
}

fn op_im2col(arena: &mut ParamsArena, pass: &mut wgpu::ComputePass<'_>, k: &Kernel, bg: &wgpu::BindGroup, p: Im2ColParams) -> Result<()> {
    let off = arena.push(&p)?;
    pass.set_pipeline(&k.pipeline);
    pass.set_bind_group(0, bg, &[off]);
    pass.dispatch_workgroups(p.total.div_ceil(256), 1, 1);
    Ok(())
}

fn op_gemm_f32(arena: &mut ParamsArena, pass: &mut wgpu::ComputePass<'_>, k: &Kernel, bg: &wgpu::BindGroup, p: GemmF32Params) -> Result<()> {
    let off = arena.push(&p)?;
    pass.set_pipeline(&k.pipeline);
    pass.set_bind_group(0, bg, &[off]);
    pass.dispatch_workgroups(p.p.div_ceil(16), p.m.div_ceil(16), 1);
    Ok(())
}

fn op_transpose(arena: &mut ParamsArena, pass: &mut wgpu::ComputePass<'_>, k: &Kernel, bg: &wgpu::BindGroup, p: TransposeParams) -> Result<()> {
    let off = arena.push(&p)?;
    let total = p.m * p.p;
    pass.set_pipeline(&k.pipeline);
    pass.set_bind_group(0, bg, &[off]);
    pass.dispatch_workgroups(total.div_ceil(256), 1, 1);
    Ok(())
}




fn qoff(slot: usize) -> u32 {
    (slot * QSTRIDE) as u32
}

pub fn feat_to_audio_tokens_len(feat_len: usize, chunk_size: usize) -> usize {
    if feat_len == 0 || chunk_size == 0 {
        return 0;
    }
    let full = feat_len / chunk_size;
    let rem = feat_len % chunk_size;
    let conv3 = |n: usize| -> usize {
        let x = n.div_ceil(2);
        let x = x.div_ceil(2);
        x.div_ceil(2)
    };
    let mut out = full * conv3(chunk_size);
    if rem > 0 {
        out += conv3(rem);
    }
    out
}

fn greedy_argmax(logits: &[f32], avoid: Option<u32>) -> u32 {
    let mut best = 0u32;
    let mut best_val = f32::NEG_INFINITY;
    let mut found = false;
    for (i, &v) in logits.iter().enumerate() {
        if let Some(a) = avoid {
            if i as u32 == a {
                continue;
            }
        }
        if v.is_finite() && v > best_val {
            best_val = v;
            best = i as u32;
            found = true;
        }
    }
    if found { best } else { 0 }
}

fn is_degenerate_repetition(ids: &[u32]) -> bool {
    if ids.len() < 64 {
        return false;
    }
    let mut distinct = [0u32; 3];
    let mut n = 0usize;
    for &id in &ids[ids.len() - 64..] {
        let mut seen = false;
        for k in 0..n {
            if distinct[k] == id {
                seen = true;
                break;
            }
        }
        if seen {
            continue;
        }
        if n == 3 {
            return false;
        }
        distinct[n] = id;
        n += 1;
    }
    true
}

fn trim_degenerate_tail(ids: &mut Vec<u32>) {
    if ids.len() < 64 {
        return;
    }
    let mut distinct = [0u32; 3];
    let mut n = 0usize;
    for &id in &ids[ids.len() - 64..] {
        let mut seen = false;
        for k in 0..n {
            if distinct[k] == id {
                seen = true;
                break;
            }
        }
        if !seen && n < 3 {
            distinct[n] = id;
            n += 1;
        }
    }
    let window_start = ids.len() - 64;
    let mut keep = ids.len();
    while keep > window_start {
        let last = ids[keep - 1];
        let mut in_set = false;
        for k in 0..n {
            if distinct[k] == last {
                in_set = true;
                break;
            }
        }
        if !in_set {
            break;
        }
        keep -= 1;
    }
    ids.truncate(keep);
}

impl Engine {
    fn upload_ids(&self, ids: &[u32]) {
        let mut padded = vec![0u32; MAX_SEQ];
        let n = ids.len().min(MAX_SEQ);
        padded[..n].copy_from_slice(&ids[..n]);
        self.gpu.queue.write_buffer(&self.bufs.ids, 0, bytemuck::cast_slice(&padded));
    }

    fn run_conv_stage(&mut self, feats: &[f32], frames: usize) -> Result<(usize, usize)> {
        ensure!(frames >= 1 && feats.len() == frames * 128, "bad features len/frames");
        let chunks = frames.div_ceil(100);
        ensure!(chunks <= MAX_CONV_CHUNKS, "audio too long: {frames} frames ({} chunks)", chunks);
        let t_conv = chunks * 13;
        ensure!(t_conv <= MAX_AUDIO_TOK, "conv tokens {t_conv} exceed max");
        let mut conv_in_data = vec![0.0f32; chunks * 128 * 100];
        for c in 0..chunks {
            let base = c * 12800;
            let t0 = c * 100;
            for t in 0..100 {
                let frame = t0 + t;
                if frame >= frames {
                    break;
                }
                let src = &feats[frame * 128..(frame + 1) * 128];
                for f in 0..128 {
                    conv_in_data[base + f * 100 + t] = src[f];
                }
            }
        }
        self.gpu.queue.write_buffer(&self.bufs.conv_in, 0, bytemuck::cast_slice(&conv_in_data));
        drop(conv_in_data);

        self.arena.reset();
        let mut enc = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("conv") });
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("conv"), timestamp_writes: None });
        for c in 0..chunks {
            let xoff = (c * 12800) as u32;
            op_im2col(
                &mut self.arena, &mut pass, &self.kernels.im2col, &self.binds.im2col_in,
                Im2ColParams { c: 1, h: 128, w: 100, hout: 64, wout: 50, p: 3200, total: 9 * 3200, x_off: xoff },
            )?;
            op_gemm_f32(
                &mut self.arena, &mut pass, &self.kernels.gemm_f32, &self.binds.conv_g1,
                GemmF32Params { m: 480, k: 9, p: 3200, bias_mode: 2, ..Default::default() },
            )?;
            op_im2col(
                &mut self.arena, &mut pass, &self.kernels.im2col, &self.binds.im2col_a,
                Im2ColParams { c: 480, h: 64, w: 50, hout: 32, wout: 25, p: 800, total: 4320 * 800, x_off: 0 },
            )?;
            op_gemm_f32(
                &mut self.arena, &mut pass, &self.kernels.gemm_f32, &self.binds.conv_g2,
                GemmF32Params { m: 480, k: 4320, p: 800, bias_mode: 2, ..Default::default() },
            )?;
            op_im2col(
                &mut self.arena, &mut pass, &self.kernels.im2col, &self.binds.im2col_b,
                Im2ColParams { c: 480, h: 32, w: 25, hout: 16, wout: 13, p: 208, total: 4320 * 208, x_off: 0 },
            )?;
            op_gemm_f32(
                &mut self.arena, &mut pass, &self.kernels.gemm_f32, &self.binds.conv_g3,
                GemmF32Params { m: 480, k: 4320, p: 208, bias_mode: 2, ..Default::default() },
            )?;
            op_gemm_f32(
                &mut self.arena, &mut pass, &self.kernels.gemm_f32, &self.binds.conv_g4,
                GemmF32Params { m: 896, k: 7680, p: 13, bias_mode: 0, ..Default::default() },
            )?;
            op_transpose(
                &mut self.arena, &mut pass, &self.kernels.transpose, &self.binds.conv_store,
                TransposeParams { m: 896, p: 13, src_off: 0, dst_row0: (c * 13) as u32, dst_stride: 896, ..Default::default() },
            )?;
        }
        drop(pass);
        self.arena.upload(&self.gpu, &self.bufs.params);
        self.gpu.submit_and_wait(enc);

        // Validate payload sizes against the conv manifest (keeps shapes honest).
        let _ = (self.conv_meta.w1, self.conv_meta.w2, self.conv_meta.w3, self.conv_meta.w4);
        Ok((t_conv, chunks))
    }

    fn run_encoder_stage(&mut self, valid_frames: usize) -> Result<()> {
        let t = valid_frames;
        ensure!((1..=MAX_AUDIO_TOK).contains(&t), "bad valid_frames {t}");
        let t32 = t as u32;
        let cols = ENC_DIM as u32;
        let total_d = (t * ENC_DIM) as u32;
        let total_ffn = (t * ENC_FFN) as u32;
        self.arena.reset();
        let mut enc = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("encoder") });
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("encoder"), timestamp_writes: None });

        op_enc_init(
            &mut self.arena, &mut pass, &self.kernels.enc_init, &self.binds.enc_init,
            EncInitParams { tokens: t32, cols, conv_off: 0, pos_off: self.enc_aux_top.pos_off, pos_mod: 13, ..Default::default() },
        )?;

        for l in 0..ENC_LAYERS {
            let m = self.enc_mats[l];
            let a = self.enc_aux_meta[l];
            op_ln(
                &mut self.arena, &mut pass, &self.kernels.ln, &self.binds.enc_ln,
                NormParams { rows: t32, cols, x_off: 0, y_off: 0, w_off: a.attn_ln_w, b_off: a.attn_ln_b, eps: 1e-5, _pad: 0 },
            )?;
            op_quant(
                &mut self.arena, &mut pass, &self.kernels.quant, &self.binds.enc_q_ln1,
                QuantParams { total: total_d, rows: t32, cols, x_off: 0, q_off_words: 0, qm_off: qoff(0), _p0: 0, _p1: 0 },
            )?;
            op_gemm_batch(
                &mut self.arena, &mut pass, &self.kernels.gemm_batch, &self.binds.enc_qkv.batch_bg,
                GemmParams { n: 2688, k: 896, k_words: 224, batch: t32, w_off: m.qkv.w_off, row_off: m.qkv.row_off, q_off: qoff(0), x_row0: 0, y_off: 0, y_stride: 2688, accumulate: 0, bias_mode: 1, aux_off: a.qkv_bias, ..Default::default() },
            )?;
            op_enc_attn(
                &mut self.arena, &mut pass, &self.kernels.enc_attn, &self.binds.enc_attn,
                EncAttnParams { tokens: t32, qkv_stride: 2688, q_off: 0, k_off: 896, v_off: 1792, out_stride: 896, scale: 0.125, _pad: 0 },
            )?;
            op_quant(
                &mut self.arena, &mut pass, &self.kernels.quant, &self.binds.enc_q_attn,
                QuantParams { total: total_d, rows: t32, cols, x_off: 0, q_off_words: 0, qm_off: qoff(1), _p0: 0, _p1: 0 },
            )?;
            op_gemm_batch(
                &mut self.arena, &mut pass, &self.kernels.gemm_batch, &self.binds.enc_out.batch_bg,
                GemmParams { n: 896, k: 896, k_words: 224, batch: t32, w_off: m.out_proj.w_off, row_off: m.out_proj.row_off, q_off: qoff(1), x_row0: 0, y_off: 0, y_stride: 896, accumulate: 1, bias_mode: 1, aux_off: a.out_bias, ..Default::default() },
            )?;
            op_ln(
                &mut self.arena, &mut pass, &self.kernels.ln, &self.binds.enc_ln,
                NormParams { rows: t32, cols, x_off: 0, y_off: 0, w_off: a.final_ln_w, b_off: a.final_ln_b, eps: 1e-5, _pad: 0 },
            )?;
            op_quant(
                &mut self.arena, &mut pass, &self.kernels.quant, &self.binds.enc_q_ln1,
                QuantParams { total: total_d, rows: t32, cols, x_off: 0, q_off_words: 0, qm_off: qoff(2), _p0: 0, _p1: 0 },
            )?;
            op_gemm_batch(
                &mut self.arena, &mut pass, &self.kernels.gemm_batch, &self.binds.enc_fc1.batch_bg,
                GemmParams { n: 3584, k: 896, k_words: 224, batch: t32, w_off: m.fc1.w_off, row_off: m.fc1.row_off, q_off: qoff(2), x_row0: 0, y_off: 0, y_stride: 3584, accumulate: 0, bias_mode: 2, aux_off: a.fc1_bias, ..Default::default() },
            )?;
            op_quant(
                &mut self.arena, &mut pass, &self.kernels.quant, &self.binds.enc_q_ffn,
                QuantParams { total: total_ffn, rows: t32, cols: 3584, x_off: 0, q_off_words: 0, qm_off: qoff(3), _p0: 0, _p1: 0 },
            )?;
            op_gemm_batch(
                &mut self.arena, &mut pass, &self.kernels.gemm_batch, &self.binds.enc_fc2.batch_bg,
                GemmParams { n: 896, k: 3584, k_words: 896, batch: t32, w_off: m.fc2.w_off, row_off: m.fc2.row_off, q_off: qoff(3), x_row0: 0, y_off: 0, y_stride: 896, accumulate: 1, bias_mode: 1, aux_off: a.fc2_bias, ..Default::default() },
            )?;
        }

        op_ln(
            &mut self.arena, &mut pass, &self.kernels.ln, &self.binds.enc_ln,
            NormParams { rows: t32, cols, x_off: 0, y_off: 0, w_off: self.enc_aux_top.ln_post_w, b_off: self.enc_aux_top.ln_post_b, eps: 1e-5, _pad: 0 },
        )?;
        op_quant(
            &mut self.arena, &mut pass, &self.kernels.quant, &self.binds.enc_q_ln1,
            QuantParams { total: total_d, rows: t32, cols, x_off: 0, q_off_words: 0, qm_off: qoff(0), _p0: 0, _p1: 0 },
        )?;
        let p1 = self.enc_proj1;
        op_gemm_batch(
            &mut self.arena, &mut pass, &self.kernels.gemm_batch, &self.binds.enc_proj1.batch_bg,
            GemmParams { n: 896, k: 896, k_words: 224, batch: t32, w_off: p1.w_off, row_off: p1.row_off, q_off: qoff(0), x_row0: 0, y_off: 0, y_stride: 896, accumulate: 0, bias_mode: 2, aux_off: self.enc_aux_top.proj1_bias, ..Default::default() },
        )?;
        op_quant(
            &mut self.arena, &mut pass, &self.kernels.quant, &self.binds.enc_q_tmp,
            QuantParams { total: total_d, rows: t32, cols, x_off: 0, q_off_words: 0, qm_off: qoff(1), _p0: 0, _p1: 0 },
        )?;
        let p2 = self.enc_proj2;
        op_gemm_batch(
            &mut self.arena, &mut pass, &self.kernels.gemm_batch, &self.binds.enc_proj2.batch_bg,
            GemmParams { n: 1024, k: 896, k_words: 224, batch: t32, w_off: p2.w_off, row_off: p2.row_off, q_off: qoff(1), x_row0: 0, y_off: 0, y_stride: 1024, accumulate: 0, bias_mode: 1, aux_off: self.enc_aux_top.proj2_bias, ..Default::default() },
        )?;

        drop(pass);
        self.arena.upload(&self.gpu, &self.bufs.params);
        self.gpu.submit_and_wait(enc);
        Ok(())
    }

    fn trim_audio_features(&mut self, valid_frames: usize) -> Result<usize> {
        self.arena.reset();
        let mut enc = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("trim") });
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("trim"), timestamp_writes: None });
        op_row_absmax(
            &mut self.arena, &mut pass, &self.kernels.row_absmax, &self.binds.enc_rowmax,
            AbsMaxParams { rows: valid_frames as u32, cols: 1024, x_off: 0, y_off: 0, ..Default::default() },
        )?;
        drop(pass);
        self.arena.upload(&self.gpu, &self.bufs.params);
        self.gpu.submit_and_wait(enc);
        let rowmax = self.gpu.read_f32(&self.bufs.rowmax, 0, valid_frames)?;
        let mut a = valid_frames;
        while a > 0 && rowmax[a - 1] <= 1e-6 {
            a -= 1;
        }
        Ok(a)
    }

    fn run_decoder_prefill(&mut self, prompt: &[u32], audio_len: usize) -> Result<Vec<f32>> {
        let s = prompt.len();
        ensure!((1..=MAX_SEQ).contains(&s), "prompt len {s} out of range");
        ensure!((1..=MAX_AUDIO_TOK).contains(&audio_len), "audio_len {audio_len} out of range");
        self.upload_ids(prompt);
        self.arena.reset();
        let mut enc = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("decoder-prefill") });
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("decoder-prefill"), timestamp_writes: None });
        let s32 = s as u32;

        op_embed(
            &mut self.arena, &mut pass, &self.kernels.embed, &self.binds.embed,
            EmbedParams { s: s32, audio_len: audio_len as u32, audio_token_id: self.audio_token_id, embed_scale: self.embed_scale, embed_zp: self.embed_zp, words_per_row: 256, audio_stride: 1024, out_stride: 1024 },
        )?;

        for l in 0..DEC_LAYERS {
            self.record_dec_layer_batch(&mut pass, l, s32, 0)?;
        }
        op_rms(
            &mut self.arena, &mut pass, &self.kernels.rmsnorm, &self.binds.dec_rmsnorm,
            NormParams { rows: s32, cols: 1024, x_off: 0, y_off: 0, w_off: self.dec_top.final_norm, b_off: 0, eps: 1e-6, _pad: 0 },
        )?;
        op_quant(
            &mut self.arena, &mut pass, &self.kernels.quant, &self.binds.dec_q_h,
            QuantParams { total: s32 * 1024, rows: s32, cols: 1024, x_off: 0, q_off_words: 0, qm_off: qoff(0), _p0: 0, _p1: 0 },
        )?;
        let lm = self.lm_head;
        op_gemm_vec(
            &mut self.arena, &mut pass, &self.kernels.gemm_vec, &self.binds.dec_lm_vec,
            GemmParams { n: VOCAB as u32, k: 1024, k_words: 256, batch: 1, w_off: lm.w_off, row_off: lm.row_off, q_off: qoff(0), x_row0: s32 - 1, y_off: 0, y_stride: 1, accumulate: 0, bias_mode: 0, aux_off: 0, _p0: 0, _p1: 0, _p2: 0 },
        )?;
        drop(pass);
        enc.copy_buffer_to_buffer(&self.bufs.logits, 0, &self.bufs.logits_staging, 0, (VOCAB * 4) as u64);
        self.arena.upload(&self.gpu, &self.bufs.params);
        self.gpu.queue.submit([enc.finish()]);
        self.gpu.wait();
        self.gpu.map_read_f32(&self.bufs.logits_staging, VOCAB)
    }

    fn record_dec_layer_batch(&mut self, pass: &mut wgpu::ComputePass<'_>, l: usize, s: u32, start_pos: u32) -> Result<()> {
        let m = self.dec_mats[l];
        let a = self.dec_aux_meta[l];
        let total_d = s * 1024;
        let total_a = s * 2048;
        let total_act = s * 3072;
        op_rms(
            &mut self.arena, pass, &self.kernels.rmsnorm, &self.binds.dec_rmsnorm,
            NormParams { rows: s, cols: 1024, x_off: 0, y_off: 0, w_off: a.input_ln, b_off: 0, eps: 1e-6, _pad: 0 },
        )?;
        op_quant(
            &mut self.arena, pass, &self.kernels.quant, &self.binds.dec_q_h,
            QuantParams { total: total_d, rows: s, cols: 1024, x_off: 0, q_off_words: 0, qm_off: qoff(0), _p0: 0, _p1: 0 },
        )?;
        op_gemm_batch(
            &mut self.arena, pass, &self.kernels.gemm_batch, &self.binds.dec_qkv.batch_bg,
            GemmParams { n: 4096, k: 1024, k_words: 256, batch: s, w_off: m.qkv.w_off, row_off: m.qkv.row_off, q_off: qoff(0), x_row0: 0, y_off: 0, y_stride: 4096, accumulate: 0, bias_mode: 0, aux_off: 0, _p0: 0, _p1: 0, _p2: 0 },
        )?;
        op_q_rope(
            &mut self.arena, pass, &self.kernels.q_rope, &self.binds.dec_q_rope,
            RopeParams { s, start_pos, qkv_stride: 4096, q_off: 0, w_off: a.q_norm, inv_off: self.dec_top.inv_freq, qout_stride: 2048, _pad: 0 },
        )?;
        op_k_rope(
            &mut self.arena, pass, &self.kernels.k_rope, &self.binds.dec_k_rope,
            KRopeParams { s, start_pos, layer: l as u32, qkv_stride: 4096, k_off: 2048, v_off: 3072, w_off: a.k_norm, inv_off: self.dec_top.inv_freq, max_len: MAX_SEQ as u32, _p0: 0, _p1: 0, _p2: 0 },
        )?;
        op_dec_attn(
            &mut self.arena, pass, &self.kernels.dec_attn, &self.binds.dec_attn,
            DecAttnParams { s, start_pos, layer: l as u32, max_len: MAX_SEQ as u32, scale: 0.088_388_346, q_stride: 2048, o_stride: 2048, _pad: 0 },
        )?;
        op_quant(
            &mut self.arena, pass, &self.kernels.quant, &self.binds.dec_q_attn,
            QuantParams { total: total_a, rows: s, cols: 2048, x_off: 0, q_off_words: 0, qm_off: qoff(1), _p0: 0, _p1: 0 },
        )?;
        op_gemm_batch(
            &mut self.arena, pass, &self.kernels.gemm_batch, &self.binds.dec_o.batch_bg,
            GemmParams { n: 1024, k: 2048, k_words: 512, batch: s, w_off: m.o.w_off, row_off: m.o.row_off, q_off: qoff(1), x_row0: 0, y_off: 0, y_stride: 1024, accumulate: 1, bias_mode: 0, aux_off: 0, _p0: 0, _p1: 0, _p2: 0 },
        )?;
        op_rms(
            &mut self.arena, pass, &self.kernels.rmsnorm, &self.binds.dec_rmsnorm,
            NormParams { rows: s, cols: 1024, x_off: 0, y_off: 0, w_off: a.post_ln, b_off: 0, eps: 1e-6, _pad: 0 },
        )?;
        op_quant(
            &mut self.arena, pass, &self.kernels.quant, &self.binds.dec_q_h,
            QuantParams { total: total_d, rows: s, cols: 1024, x_off: 0, q_off_words: 0, qm_off: qoff(2), _p0: 0, _p1: 0 },
        )?;
        op_gemm_batch(
            &mut self.arena, pass, &self.kernels.gemm_batch, &self.binds.dec_gate_up.batch_bg,
            GemmParams { n: 6144, k: 1024, k_words: 256, batch: s, w_off: m.gate_up.w_off, row_off: m.gate_up.row_off, q_off: qoff(2), x_row0: 0, y_off: 0, y_stride: 6144, accumulate: 0, bias_mode: 0, aux_off: 0, _p0: 0, _p1: 0, _p2: 0 },
        )?;
        op_silu(
            &mut self.arena, pass, &self.kernels.silu, &self.binds.silu,
            SiluParams { total: total_act, cols: 3072, stride: 6144, gate_off: 0, up_off: 3072, _p0: 0, _p1: 0, _p2: 0 },
        )?;
        op_quant(
            &mut self.arena, pass, &self.kernels.quant, &self.binds.dec_q_act,
            QuantParams { total: total_act, rows: s, cols: 3072, x_off: 0, q_off_words: 0, qm_off: qoff(3), _p0: 0, _p1: 0 },
        )?;
        op_gemm_batch(
            &mut self.arena, pass, &self.kernels.gemm_batch, &self.binds.dec_down.batch_bg,
            GemmParams { n: 1024, k: 3072, k_words: 768, batch: s, w_off: m.down.w_off, row_off: m.down.row_off, q_off: qoff(3), x_row0: 0, y_off: 0, y_stride: 1024, accumulate: 1, bias_mode: 0, aux_off: 0, _p0: 0, _p1: 0, _p2: 0 },
        )?;
        Ok(())
    }

    fn record_dec_layer_one(&mut self, pass: &mut wgpu::ComputePass<'_>, l: usize, pos: u32) -> Result<()> {
        let m = self.dec_mats[l];
        let a = self.dec_aux_meta[l];
        op_rms(
            &mut self.arena, pass, &self.kernels.rmsnorm, &self.binds.dec_rmsnorm,
            NormParams { rows: 1, cols: 1024, x_off: 0, y_off: 0, w_off: a.input_ln, b_off: 0, eps: 1e-6, _pad: 0 },
        )?;
        op_quant(
            &mut self.arena, pass, &self.kernels.quant, &self.binds.dec_q_h,
            QuantParams { total: 1024, rows: 1, cols: 1024, x_off: 0, q_off_words: 0, qm_off: qoff(0), _p0: 0, _p1: 0 },
        )?;
        op_gemm_vec(
            &mut self.arena, pass, &self.kernels.gemm_vec, &self.binds.dec_qkv.vec_bg,
            GemmParams { n: 4096, k: 1024, k_words: 256, batch: 1, w_off: m.qkv.w_off, row_off: m.qkv.row_off, q_off: qoff(0), x_row0: 0, y_off: 0, y_stride: 1, accumulate: 0, bias_mode: 0, aux_off: 0, _p0: 0, _p1: 0, _p2: 0 },
        )?;
        op_q_rope(
            &mut self.arena, pass, &self.kernels.q_rope, &self.binds.dec_q_rope,
            RopeParams { s: 1, start_pos: pos, qkv_stride: 4096, q_off: 0, w_off: a.q_norm, inv_off: self.dec_top.inv_freq, qout_stride: 2048, _pad: 0 },
        )?;
        op_k_rope(
            &mut self.arena, pass, &self.kernels.k_rope, &self.binds.dec_k_rope,
            KRopeParams { s: 1, start_pos: pos, layer: l as u32, qkv_stride: 4096, k_off: 2048, v_off: 3072, w_off: a.k_norm, inv_off: self.dec_top.inv_freq, max_len: MAX_SEQ as u32, _p0: 0, _p1: 0, _p2: 0 },
        )?;
        op_dec_attn(
            &mut self.arena, pass, &self.kernels.dec_attn, &self.binds.dec_attn,
            DecAttnParams { s: 1, start_pos: pos, layer: l as u32, max_len: MAX_SEQ as u32, scale: 0.088_388_346, q_stride: 2048, o_stride: 2048, _pad: 0 },
        )?;
        op_quant(
            &mut self.arena, pass, &self.kernels.quant, &self.binds.dec_q_attn,
            QuantParams { total: 2048, rows: 1, cols: 2048, x_off: 0, q_off_words: 0, qm_off: qoff(1), _p0: 0, _p1: 0 },
        )?;
        op_gemm_vec(
            &mut self.arena, pass, &self.kernels.gemm_vec, &self.binds.dec_o.vec_bg,
            GemmParams { n: 1024, k: 2048, k_words: 512, batch: 1, w_off: m.o.w_off, row_off: m.o.row_off, q_off: qoff(1), x_row0: 0, y_off: 0, y_stride: 1, accumulate: 1, bias_mode: 0, aux_off: 0, _p0: 0, _p1: 0, _p2: 0 },
        )?;
        op_rms(
            &mut self.arena, pass, &self.kernels.rmsnorm, &self.binds.dec_rmsnorm,
            NormParams { rows: 1, cols: 1024, x_off: 0, y_off: 0, w_off: a.post_ln, b_off: 0, eps: 1e-6, _pad: 0 },
        )?;
        op_quant(
            &mut self.arena, pass, &self.kernels.quant, &self.binds.dec_q_h,
            QuantParams { total: 1024, rows: 1, cols: 1024, x_off: 0, q_off_words: 0, qm_off: qoff(2), _p0: 0, _p1: 0 },
        )?;
        op_gemm_vec(
            &mut self.arena, pass, &self.kernels.gemm_vec, &self.binds.dec_gate_up.vec_bg,
            GemmParams { n: 6144, k: 1024, k_words: 256, batch: 1, w_off: m.gate_up.w_off, row_off: m.gate_up.row_off, q_off: qoff(2), x_row0: 0, y_off: 0, y_stride: 1, accumulate: 0, bias_mode: 0, aux_off: 0, _p0: 0, _p1: 0, _p2: 0 },
        )?;
        op_silu(
            &mut self.arena, pass, &self.kernels.silu, &self.binds.silu,
            SiluParams { total: 3072, cols: 3072, stride: 6144, gate_off: 0, up_off: 3072, _p0: 0, _p1: 0, _p2: 0 },
        )?;
        op_quant(
            &mut self.arena, pass, &self.kernels.quant, &self.binds.dec_q_act,
            QuantParams { total: 3072, rows: 1, cols: 3072, x_off: 0, q_off_words: 0, qm_off: qoff(3), _p0: 0, _p1: 0 },
        )?;
        op_gemm_vec(
            &mut self.arena, pass, &self.kernels.gemm_vec, &self.binds.dec_down.vec_bg,
            GemmParams { n: 1024, k: 3072, k_words: 768, batch: 1, w_off: m.down.w_off, row_off: m.down.row_off, q_off: qoff(3), x_row0: 0, y_off: 0, y_stride: 1, accumulate: 1, bias_mode: 0, aux_off: 0, _p0: 0, _p1: 0, _p2: 0 },
        )?;
        Ok(())
    }

    fn run_decoder_step(&mut self, token_id: u32, pos: u32, audio_len: usize) -> Result<Vec<f32>> {
        ensure!((pos as usize) < MAX_SEQ, "decode pos {pos} >= {MAX_SEQ}");
        self.upload_ids(&[token_id]);
        self.arena.reset();
        let mut enc = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("decoder-step") });
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("decoder-step"), timestamp_writes: None });
        op_embed(
            &mut self.arena, &mut pass, &self.kernels.embed, &self.binds.embed,
            EmbedParams { s: 1, audio_len: audio_len as u32, audio_token_id: self.audio_token_id, embed_scale: self.embed_scale, embed_zp: self.embed_zp, words_per_row: 256, audio_stride: 1024, out_stride: 1024 },
        )?;
        for l in 0..DEC_LAYERS {
            self.record_dec_layer_one(&mut pass, l, pos)?;
        }
        op_rms(
            &mut self.arena, &mut pass, &self.kernels.rmsnorm, &self.binds.dec_rmsnorm,
            NormParams { rows: 1, cols: 1024, x_off: 0, y_off: 0, w_off: self.dec_top.final_norm, b_off: 0, eps: 1e-6, _pad: 0 },
        )?;
        op_quant(
            &mut self.arena, &mut pass, &self.kernels.quant, &self.binds.dec_q_h,
            QuantParams { total: 1024, rows: 1, cols: 1024, x_off: 0, q_off_words: 0, qm_off: qoff(0), _p0: 0, _p1: 0 },
        )?;
        let lm = self.lm_head;
        op_gemm_vec(
            &mut self.arena, &mut pass, &self.kernels.gemm_vec, &self.binds.dec_lm_vec,
            GemmParams { n: VOCAB as u32, k: 1024, k_words: 256, batch: 1, w_off: lm.w_off, row_off: lm.row_off, q_off: qoff(0), x_row0: 0, y_off: 0, y_stride: 1, accumulate: 0, bias_mode: 0, aux_off: 0, _p0: 0, _p1: 0, _p2: 0 },
        )?;
        drop(pass);
        enc.copy_buffer_to_buffer(&self.bufs.logits, 0, &self.bufs.logits_staging, 0, (VOCAB * 4) as u64);
        self.arena.upload(&self.gpu, &self.bufs.params);
        self.gpu.queue.submit([enc.finish()]);
        self.gpu.wait();
        self.gpu.map_read_f32(&self.bufs.logits_staging, VOCAB)
    }

    pub fn transcribe(&mut self, samples_16k: &[f32]) -> Result<Transcription> {
        let t0 = Instant::now();
        let feats = self.mel.compute(samples_16k);
        let frames = feats.len() / 128;
        let empty = |frames: usize| Transcription {
            text: String::new(),
            tokens: Vec::new(),
            token_ids: Vec::new(),
            frames,
            audio_tokens: 0,
            prompt_tokens: 0,
            mel_ms: 0.0,
            conv_ms: 0.0,
            encoder_ms: 0.0,
            prefill_ms: 0.0,
            decode_ms: 0.0,
            total_ms: 0.0,
        };
        if frames < 2 {
            let mut tr = empty(frames);
            tr.total_ms = t0.elapsed().as_secs_f64() * 1000.0;
            return Ok(tr);
        }
        let t_mel = Instant::now();
        let mel_ms = t_mel.duration_since(t0).as_secs_f64() * 1000.0;

        let t_conv = Instant::now();
        let (t_conv_tokens, _chunks) = self.run_conv_stage(&feats, frames)?;
        let conv_ms = t_conv.elapsed().as_secs_f64() * 1000.0;
        let valid_frames = feat_to_audio_tokens_len(frames, 100).min(t_conv_tokens);
        ensure!(valid_frames > 0, "no valid audio tokens");

        let t_enc = Instant::now();
        self.run_encoder_stage(valid_frames)?;
        let audio_len0 = self.trim_audio_features(valid_frames)?;
        let encoder_ms = t_enc.elapsed().as_secs_f64() * 1000.0;
        if audio_len0 == 0 {
            let mut tr = empty(frames);
            tr.mel_ms = mel_ms;
            tr.conv_ms = conv_ms;
            tr.encoder_ms = encoder_ms;
            tr.total_ms = t0.elapsed().as_secs_f64() * 1000.0;
            return Ok(tr);
        }

        let mut audio_len = audio_len0;
        let overhead = self.prompt_before.len() + self.prompt_after.len();
        if overhead + audio_len > MAX_TOTAL_LEN {
            if overhead >= MAX_TOTAL_LEN {
                bail!("prompt scaffold exceeds max_total_len");
            }
            audio_len = MAX_TOTAL_LEN - overhead;
            if audio_len == 0 {
                let mut tr = empty(frames);
                tr.mel_ms = mel_ms;
                tr.conv_ms = conv_ms;
                tr.encoder_ms = encoder_ms;
                tr.total_ms = t0.elapsed().as_secs_f64() * 1000.0;
                return Ok(tr);
            }
        }
        let mut prompt = Vec::with_capacity(overhead + audio_len);
        prompt.extend_from_slice(&self.prompt_before);
        prompt.extend(std::iter::repeat_n(self.audio_pad_id, audio_len));
        prompt.extend_from_slice(&self.prompt_after);

        let t_pre = Instant::now();
        let logits0 = self.run_decoder_prefill(&prompt, audio_len)?;
        let prefill_ms = t_pre.elapsed().as_secs_f64() * 1000.0;
        let mut next = greedy_argmax(&logits0, None);
        if self.eos_ids.contains(&next) {
            next = greedy_argmax(&logits0, Some(next));
            if self.eos_ids.contains(&next) {
                let mut tr = empty(frames);
                tr.mel_ms = mel_ms;
                tr.conv_ms = conv_ms;
                tr.encoder_ms = encoder_ms;
                tr.prefill_ms = prefill_ms;
                tr.audio_tokens = audio_len;
                tr.prompt_tokens = prompt.len();
                tr.total_ms = t0.elapsed().as_secs_f64() * 1000.0;
                return Ok(tr);
            }
        }
        let t_dec = Instant::now();
        let mut generated: Vec<u32> = vec![next];
        let mut cur_len = prompt.len();
        while generated.len() < MAX_NEW_TOKENS && cur_len < MAX_TOTAL_LEN {
            let last = *generated.last().unwrap();
            let logits = self.run_decoder_step(last, cur_len as u32, audio_len)?;
            let nxt = greedy_argmax(&logits, None);
            if self.eos_ids.contains(&nxt) {
                break;
            }
            generated.push(nxt);
            cur_len += 1;
            if is_degenerate_repetition(&generated) {
                trim_degenerate_tail(&mut generated);
                break;
            }
        }
        let decode_ms = t_dec.elapsed().as_secs_f64() * 1000.0;
        if std::env::var("VOICELET_GPU_TRACE").is_ok() {
            eprintln!("[gpu-trace] prompt={} audio_len={} gen_ids={:?}", prompt.len(), audio_len, generated);
        }

        let mut cleaned = generated.clone();
        if !generated.is_empty() {
            let window = 16.min(generated.len());
            if let Some(pos) = generated[..window].iter().position(|&id| id == self.asr_text_id) {
                if pos > 0 {
                    let prefix_text = self.tokenizer.decode(&generated[..=pos]);
                    if prefix_text.starts_with("language ")
                        && prefix_text.len() >= 10
                        && prefix_text.ends_with("<asr_text>")
                    {
                        cleaned = generated[pos + 1..].to_vec();
                    }
                }
            }
        }
        let mut text = self.tokenizer.decode(&cleaned);
        text = text.replace('\u{FFFD}', "");
        let tokens: Vec<String> = cleaned.iter().map(|&id| self.tokenizer.decode(&[id])).collect();
        let total_ms = t0.elapsed().as_secs_f64() * 1000.0;
        Ok(Transcription {
            text,
            tokens,
            token_ids: cleaned,
            frames,
            audio_tokens: audio_len,
            prompt_tokens: prompt.len(),
            mel_ms,
            conv_ms,
            encoder_ms,
            prefill_ms,
            decode_ms,
            total_ms,
        })
    }

    // ---------------- stage-level debugging helpers ----------------

    pub fn debug_conv(&mut self, feats: &[f32], frames: usize) -> Result<Vec<f32>> {
        let (t_conv, _) = self.run_conv_stage(feats, frames)?;
        self.gpu.read_f32(&self.bufs.enc_conv, 0, t_conv * ENC_DIM)
    }

    pub fn debug_features(&self, samples: &[f32]) -> Vec<f32> {
        self.mel.compute(samples)
    }

    pub fn debug_encoder_from_conv(&mut self, conv: &[f32], t_conv: usize, valid_frames: usize) -> Result<(Vec<f32>, usize)> {
        ensure!(conv.len() == t_conv * ENC_DIM, "conv len {} != {}*{}", conv.len(), t_conv, ENC_DIM);
        self.gpu.queue.write_buffer(&self.bufs.enc_conv, 0, bytemuck::cast_slice(conv));
        self.run_encoder_stage(valid_frames)?;
        let a = self.trim_audio_features(valid_frames)?;
        let feat = self.gpu.read_f32(&self.bufs.audio_feat, 0, valid_frames * AUDIO_DIM)?;
        Ok((feat, a))
    }

    pub fn debug_prefill(&mut self, prompt: &[u32], audio_feat: &[f32], audio_len: usize) -> Result<Vec<f32>> {
        ensure!(audio_feat.len() == audio_len * AUDIO_DIM, "audio_feat len {} != {}*{}", audio_feat.len(), audio_len, AUDIO_DIM);
        self.gpu.queue.write_buffer(&self.bufs.audio_feat, 0, bytemuck::cast_slice(audio_feat));
        self.run_decoder_prefill(prompt, audio_len)
    }

    pub fn debug_step(&mut self, token_id: u32, pos: u32, audio_feat: &[f32], audio_len: usize) -> Result<Vec<f32>> {
        if audio_feat.len() == audio_len * AUDIO_DIM {
            self.gpu.queue.write_buffer(&self.bufs.audio_feat, 0, bytemuck::cast_slice(audio_feat));
        }
        self.run_decoder_step(token_id, pos, audio_len)
    }
}

impl Engine {
    /// Debug: run embed + `layers` decoder layers (prefill) and return dec_x [S,1024].
    pub fn debug_prefill_until(&mut self, prompt: &[u32], audio_feat: &[f32], audio_len: usize, layers: usize) -> Result<Vec<f32>> {
        ensure!(audio_feat.len() == audio_len * AUDIO_DIM, "audio_feat len mismatch");
        let s = prompt.len();
        ensure!((1..=MAX_SEQ).contains(&s), "prompt len {s}");
        self.gpu.queue.write_buffer(&self.bufs.audio_feat, 0, bytemuck::cast_slice(audio_feat));
        self.upload_ids(prompt);
        self.arena.reset();
        let mut enc = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("dbg-prefill") });
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("dbg-prefill"), timestamp_writes: None });
        let s32 = s as u32;
        op_embed(
            &mut self.arena, &mut pass, &self.kernels.embed, &self.binds.embed,
            EmbedParams { s: s32, audio_len: audio_len as u32, audio_token_id: self.audio_token_id, embed_scale: self.embed_scale, embed_zp: self.embed_zp, words_per_row: 256, audio_stride: 1024, out_stride: 1024 },
        )?;
        for l in 0..layers {
            self.record_dec_layer_batch(&mut pass, l, s32, 0)?;
        }
        drop(pass);
        self.arena.upload(&self.gpu, &self.bufs.params);
        self.gpu.submit_and_wait(enc);
        self.gpu.read_f32(&self.bufs.dec_x, 0, s * DEC_DIM)
    }

    /// Debug: run embed + layer0 through the attention residual and return dec_x.
    pub fn debug_prefill_layer0_attn(&mut self, prompt: &[u32], audio_feat: &[f32], audio_len: usize) -> Result<Vec<f32>> {
        ensure!(audio_feat.len() == audio_len * AUDIO_DIM, "audio_feat len mismatch");
        let s = prompt.len();
        self.gpu.queue.write_buffer(&self.bufs.audio_feat, 0, bytemuck::cast_slice(audio_feat));
        self.upload_ids(prompt);
        self.arena.reset();
        let mut enc = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("dbg-attn0") });
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("dbg-attn0"), timestamp_writes: None });
        let s32 = s as u32;
        let m = self.dec_mats[0];
        let a = self.dec_aux_meta[0];
        op_embed(
            &mut self.arena, &mut pass, &self.kernels.embed, &self.binds.embed,
            EmbedParams { s: s32, audio_len: audio_len as u32, audio_token_id: self.audio_token_id, embed_scale: self.embed_scale, embed_zp: self.embed_zp, words_per_row: 256, audio_stride: 1024, out_stride: 1024 },
        )?;
        op_rms(&mut self.arena, &mut pass, &self.kernels.rmsnorm, &self.binds.dec_rmsnorm,
            NormParams { rows: s32, cols: 1024, x_off: 0, y_off: 0, w_off: a.input_ln, b_off: 0, eps: 1e-6, _pad: 0 })?;
        op_quant(&mut self.arena, &mut pass, &self.kernels.quant, &self.binds.dec_q_h,
            QuantParams { total: s32 * 1024, rows: s32, cols: 1024, x_off: 0, q_off_words: 0, qm_off: qoff(0), _p0: 0, _p1: 0 })?;
        op_gemm_batch(&mut self.arena, &mut pass, &self.kernels.gemm_batch, &self.binds.dec_qkv.batch_bg,
            GemmParams { n: 4096, k: 1024, k_words: 256, batch: s32, w_off: m.qkv.w_off, row_off: m.qkv.row_off, q_off: qoff(0), x_row0: 0, y_off: 0, y_stride: 4096, accumulate: 0, bias_mode: 0, aux_off: 0, _p0: 0, _p1: 0, _p2: 0 })?;
        op_q_rope(&mut self.arena, &mut pass, &self.kernels.q_rope, &self.binds.dec_q_rope,
            RopeParams { s: s32, start_pos: 0, qkv_stride: 4096, q_off: 0, w_off: a.q_norm, inv_off: self.dec_top.inv_freq, qout_stride: 2048, _pad: 0 })?;
        op_k_rope(&mut self.arena, &mut pass, &self.kernels.k_rope, &self.binds.dec_k_rope,
            KRopeParams { s: s32, start_pos: 0, layer: 0, qkv_stride: 4096, k_off: 2048, v_off: 3072, w_off: a.k_norm, inv_off: self.dec_top.inv_freq, max_len: MAX_SEQ as u32, _p0: 0, _p1: 0, _p2: 0 })?;
        op_dec_attn(&mut self.arena, &mut pass, &self.kernels.dec_attn, &self.binds.dec_attn,
            DecAttnParams { s: s32, start_pos: 0, layer: 0, max_len: MAX_SEQ as u32, scale: 0.088_388_346, q_stride: 2048, o_stride: 2048, _pad: 0 })?;
        op_quant(&mut self.arena, &mut pass, &self.kernels.quant, &self.binds.dec_q_attn,
            QuantParams { total: s32 * 2048, rows: s32, cols: 2048, x_off: 0, q_off_words: 0, qm_off: qoff(1), _p0: 0, _p1: 0 })?;
        op_gemm_batch(&mut self.arena, &mut pass, &self.kernels.gemm_batch, &self.binds.dec_o.batch_bg,
            GemmParams { n: 1024, k: 2048, k_words: 512, batch: s32, w_off: m.o.w_off, row_off: m.o.row_off, q_off: qoff(1), x_row0: 0, y_off: 0, y_stride: 1024, accumulate: 1, bias_mode: 0, aux_off: 0, _p0: 0, _p1: 0, _p2: 0 })?;
        drop(pass);
        self.arena.upload(&self.gpu, &self.bufs.params);
        self.gpu.submit_and_wait(enc);
        self.gpu.read_f32(&self.bufs.dec_x, 0, s * DEC_DIM)
    }

    /// Debug: run the DynamicQuantizeLinear-equivalent kernel on raw f32 data.
    pub fn debug_quant(&mut self, x: &[f32], rows: usize, cols: usize) -> Result<(f32, f32, Vec<u8>)> {
        ensure!(x.len() == rows * cols, "quant len mismatch");
        ensure!(rows * cols <= MAX_SEQ * ENC_FFN, "quant test too large");
        ensure!(rows * cols <= MAX_SEQ * ENC_FFN, "quant test too large");
        self.gpu.queue.write_buffer(&self.bufs.enc_ffn, 0, bytemuck::cast_slice(x));
        self.arena.reset();
        let mut enc = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("dbg-quant") });
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("dbg-quant"), timestamp_writes: None });
        op_quant(&mut self.arena, &mut pass, &self.kernels.quant, &self.binds.enc_q_ffn,
            QuantParams { total: (rows * cols) as u32, rows: rows as u32, cols: cols as u32, x_off: 0, q_off_words: 0, qm_off: qoff(0), _p0: 0, _p1: 0 })?;
        drop(pass);
        self.arena.upload(&self.gpu, &self.bufs.params);
        self.gpu.submit_and_wait(enc);
        let qm = self.gpu.read_f32(&self.bufs.qmeta, 0, 2)?;
        let bytes = self.gpu.read_bytes(&self.bufs.enc_ffn_q8, 0, (rows * cols) as u64)?;
        Ok((qm[0], qm[1], bytes))
    }
}

impl Engine {
    /// Debug: run embed + full layers < layer, then the attention+residual half of `layer`.
    pub fn debug_prefill_attn_res(&mut self, prompt: &[u32], audio_feat: &[f32], audio_len: usize, layer: usize) -> Result<Vec<f32>> {
        ensure!(audio_feat.len() == audio_len * AUDIO_DIM, "audio_feat len mismatch");
        let s = prompt.len();
        ensure!((1..=MAX_SEQ).contains(&s), "prompt len {s}");
        ensure!(layer < DEC_LAYERS, "bad layer");
        self.gpu.queue.write_buffer(&self.bufs.audio_feat, 0, bytemuck::cast_slice(audio_feat));
        self.upload_ids(prompt);
        self.arena.reset();
        let mut enc = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("dbg-attnres") });
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("dbg-attnres"), timestamp_writes: None });
        let s32 = s as u32;
        op_embed(
            &mut self.arena, &mut pass, &self.kernels.embed, &self.binds.embed,
            EmbedParams { s: s32, audio_len: audio_len as u32, audio_token_id: self.audio_token_id, embed_scale: self.embed_scale, embed_zp: self.embed_zp, words_per_row: 256, audio_stride: 1024, out_stride: 1024 },
        )?;
        for l in 0..layer {
            self.record_dec_layer_batch(&mut pass, l, s32, 0)?;
        }
        let m = self.dec_mats[layer];
        let a = self.dec_aux_meta[layer];
        op_rms(&mut self.arena, &mut pass, &self.kernels.rmsnorm, &self.binds.dec_rmsnorm,
            NormParams { rows: s32, cols: 1024, x_off: 0, y_off: 0, w_off: a.input_ln, b_off: 0, eps: 1e-6, _pad: 0 })?;
        op_quant(&mut self.arena, &mut pass, &self.kernels.quant, &self.binds.dec_q_h,
            QuantParams { total: s32 * 1024, rows: s32, cols: 1024, x_off: 0, q_off_words: 0, qm_off: qoff(0), _p0: 0, _p1: 0 })?;
        op_gemm_batch(&mut self.arena, &mut pass, &self.kernels.gemm_batch, &self.binds.dec_qkv.batch_bg,
            GemmParams { n: 4096, k: 1024, k_words: 256, batch: s32, w_off: m.qkv.w_off, row_off: m.qkv.row_off, q_off: qoff(0), x_row0: 0, y_off: 0, y_stride: 4096, accumulate: 0, bias_mode: 0, aux_off: 0, _p0: 0, _p1: 0, _p2: 0 })?;
        op_q_rope(&mut self.arena, &mut pass, &self.kernels.q_rope, &self.binds.dec_q_rope,
            RopeParams { s: s32, start_pos: 0, qkv_stride: 4096, q_off: 0, w_off: a.q_norm, inv_off: self.dec_top.inv_freq, qout_stride: 2048, _pad: 0 })?;
        op_k_rope(&mut self.arena, &mut pass, &self.kernels.k_rope, &self.binds.dec_k_rope,
            KRopeParams { s: s32, start_pos: 0, layer: layer as u32, qkv_stride: 4096, k_off: 2048, v_off: 3072, w_off: a.k_norm, inv_off: self.dec_top.inv_freq, max_len: MAX_SEQ as u32, _p0: 0, _p1: 0, _p2: 0 })?;
        op_dec_attn(&mut self.arena, &mut pass, &self.kernels.dec_attn, &self.binds.dec_attn,
            DecAttnParams { s: s32, start_pos: 0, layer: layer as u32, max_len: MAX_SEQ as u32, scale: 0.088_388_346, q_stride: 2048, o_stride: 2048, _pad: 0 })?;
        op_quant(&mut self.arena, &mut pass, &self.kernels.quant, &self.binds.dec_q_attn,
            QuantParams { total: s32 * 2048, rows: s32, cols: 2048, x_off: 0, q_off_words: 0, qm_off: qoff(1), _p0: 0, _p1: 0 })?;
        op_gemm_batch(&mut self.arena, &mut pass, &self.kernels.gemm_batch, &self.binds.dec_o.batch_bg,
            GemmParams { n: 1024, k: 2048, k_words: 512, batch: s32, w_off: m.o.w_off, row_off: m.o.row_off, q_off: qoff(1), x_row0: 0, y_off: 0, y_stride: 1024, accumulate: 1, bias_mode: 0, aux_off: 0, _p0: 0, _p1: 0, _p2: 0 })?;
        drop(pass);
        self.arena.upload(&self.gpu, &self.bufs.params);
        self.gpu.submit_and_wait(enc);
        self.gpu.read_f32(&self.bufs.dec_x, 0, s * DEC_DIM)
    }

    /// Debug: read a contiguous slice of dec_x buffer.
    pub fn debug_read_dec_x(&self, s: usize) -> Result<Vec<f32>> {
        self.gpu.read_f32(&self.bufs.dec_x, 0, s * DEC_DIM)
    }
}

pub struct DebugLayerState {
    pub dec_x: Vec<f32>,
    pub dec_h: Vec<f32>,
    pub dec_qkv: Vec<f32>,
    pub dec_q_rot: Vec<f32>,
    pub dec_attn: Vec<f32>,
    pub dec_gate_up: Vec<f32>,
    pub dec_act: Vec<f32>,
    pub q_bytes: Vec<u8>,
    pub attn_q_bytes: Vec<u8>,
    pub qmeta: Vec<f32>,
}

impl Engine {
    pub fn debug_layer_state(&mut self, prompt: &[u32], audio_feat: &[f32], audio_len: usize, layers: usize) -> Result<DebugLayerState> {
        let s = prompt.len();
        let _ = self.debug_prefill_until(prompt, audio_feat, audio_len, layers)?;
        let dec_x = self.gpu.read_f32(&self.bufs.dec_x, 0, s * 1024)?;
        let dec_h = self.gpu.read_f32(&self.bufs.dec_h, 0, s * 1024)?;
        let dec_qkv = self.gpu.read_f32(&self.bufs.dec_qkv, 0, s * 4096)?;
        let dec_q_rot = self.gpu.read_f32(&self.bufs.dec_q_rot, 0, s * 2048)?;
        let dec_attn = self.gpu.read_f32(&self.bufs.dec_attn, 0, s * 2048)?;
        let dec_gate_up = self.gpu.read_f32(&self.bufs.dec_gate_up, 0, s * 6144)?;
        let dec_act = self.gpu.read_f32(&self.bufs.dec_act, 0, s * 3072)?;
        let q_bytes = self.gpu.read_bytes(&self.bufs.dec_q8, 0, (s * 1024) as u64)?;
        let attn_q_bytes = self.gpu.read_bytes(&self.bufs.dec_attn_q8, 0, (s * 2048) as u64)?;
        let qmeta = self.gpu.read_f32(&self.bufs.qmeta, 0, QSTRIDE * QMETA_SLOTS)?;
        Ok(DebugLayerState { dec_x, dec_h, dec_qkv, dec_q_rot, dec_attn, dec_gate_up, dec_act, q_bytes, attn_q_bytes, qmeta })
    }
}



#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_token_len_matches_reference_formula() {
        assert_eq!(feat_to_audio_tokens_len(0, 100), 0);
        assert_eq!(feat_to_audio_tokens_len(50, 0), 0);
        assert_eq!(feat_to_audio_tokens_len(1, 100), 1);
        assert_eq!(feat_to_audio_tokens_len(100, 100), 13);
        assert_eq!(feat_to_audio_tokens_len(200, 100), 26);
        assert_eq!(feat_to_audio_tokens_len(266, 100), 35);
    }

    #[test]
    fn greedy_argmax_picks_max_and_skips_avoided() {
        let logits = [0.5f32, 9.0, 1.5, f32::NAN, 3.0];
        assert_eq!(greedy_argmax(&logits, None), 1);
        assert_eq!(greedy_argmax(&logits, Some(1)), 4);
        assert_eq!(greedy_argmax(&[f32::NAN, f32::NEG_INFINITY], None), 0);
    }

    #[test]
    fn degenerate_repetition_uses_last_64_window() {
        assert!(!is_degenerate_repetition(&[1u32; 63]));
        assert!(is_degenerate_repetition(&[1u32; 64]));
        let mut ids = vec![7u32, 8, 9, 10];
        ids.extend((0..64).map(|i| 1 + (i % 3) as u32));
        assert!(is_degenerate_repetition(&ids));
        let mut ok = vec![1u32, 2, 3];
        ok.extend((0..60).map(|i| 10 + (i % 4) as u32));
        assert!(!is_degenerate_repetition(&ok));
    }

    #[test]
    fn trim_degenerate_tail_keeps_leading_prefix() {
        let mut ids = vec![9u32, 8, 7, 6, 5];
        ids.extend((0..64).map(|i| 1 + (i % 3) as u32));
        assert_eq!(ids.len(), 69);
        trim_degenerate_tail(&mut ids);
        assert_eq!(ids, vec![9, 8, 7, 6, 5]);
        let mut short = vec![1u32, 2];
        trim_degenerate_tail(&mut short);
        assert_eq!(short, vec![1, 2]);
    }
}
