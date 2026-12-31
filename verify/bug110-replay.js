// BUG-110 复跑诊断：把显式提供的外部测试/合成 WAV（不是用户录音留样）分别送当前 GPU / CPU 离线 Qwen，
// 比较字数/文本/是否稳定。应用从 2026-12-31 起不再留样用户录音，所以样本目录必须由调用方显式给出。
// 用法：node verify/bug110-replay.js [exe路径] [gpu重复次数] <WAV文件或目录>（或设 BUG110_WAV_DIR）
const { spawnSync } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = path.resolve(__dirname, '..');
const EXE = path.resolve(ROOT, process.argv[2] || 'app/voicelet.exe');
const LOOPS = Math.max(1, Number(process.argv[3] || process.env.BUG110_LOOPS || 3));
const SAMPLE = process.argv[4] || process.env.BUG110_WAV_DIR || '';
const OUT = path.join(ROOT, '_tmp', 'bug110-replay');
const norm = (s) => String(s || '').replace(/\s+/g, '').replace(/[，。！？；：、,.!?;:]/g, '');

function run(args) {
  const r = spawnSync(EXE, args, { cwd: path.dirname(EXE), encoding: 'utf8', timeout: 120000, windowsHide: true });
  const text = `${r.stdout || ''}\n${r.stderr || ''}`;
  const lines = text.split(/\r?\n/).map((s) => s.trim()).filter(Boolean);
  for (let i = lines.length - 1; i >= 0; i--) {
    if (lines[i].startsWith('{')) {
      try { return { ok: true, json: JSON.parse(lines[i]), raw: lines[i], exit: r.status }; } catch (_) {}
    }
  }
  return { ok: false, error: (r.error && r.error.message) || text.slice(-500), exit: r.status };
}

function main() {
  if (!SAMPLE) {
    console.error('用法：node verify/bug110-replay.js [exe路径] [gpu重复次数] <WAV文件或目录>（或设 BUG110_WAV_DIR）');
    console.error('不提供样本目录时不会读取任何用户录音。');
    process.exit(2);
  }
  const samplePath = path.resolve(SAMPLE);
  fs.mkdirSync(OUT, { recursive: true });
  const stat = fs.statSync(samplePath);
  const wavs = stat.isDirectory()
    ? fs.readdirSync(samplePath).filter((f) => /\.wav$/i.test(f))
      .map((f) => path.join(samplePath, f))
      .sort((a, b) => fs.statSync(b).mtimeMs - fs.statSync(a).mtimeMs)
    : [samplePath];
  if (!wavs.length) {
    console.error(`样本目录没有 WAV：${samplePath}`);
    process.exit(2);
  }
  const rows = [];
  for (const wav of wavs) {
    const base = path.basename(wav, '.wav');
    const sidePath = wav.replace(/\.wav$/i, '.json');
    let side = null;
    if (fs.existsSync(sidePath)) { try { side = JSON.parse(fs.readFileSync(sidePath, 'utf8')); } catch (_) {} }
    const gpuRun = run([`--selftest-gpu=${wav}`, '--engine=qwen', `--gpu-loop=${LOOPS}`]);
    const cpuRun = run([`--selftest-offline-inproc=${wav}`, '--engine=qwen']);
    const gpuTexts = [];
    let gpuState = 'error';
    let gpuError = gpuRun.error || '';
    if (gpuRun.ok) {
      gpuState = gpuRun.json.state || 'unknown';
      for (const x of (gpuRun.json.results || [])) {
        if (x.error) gpuError = gpuError || x.error;
        else if (typeof x.text === 'string') gpuTexts.push(x.text);
      }
      if (!gpuTexts.length) gpuError = gpuError || gpuRun.json.reason || 'no gpu text';
    }
    const gpuText = gpuTexts[0] || '';
    const cpuText = cpuRun.ok ? (cpuRun.json.text || '') : '';
    const gpuNorm = norm(gpuText);
    const cpuNorm = norm(cpuText);
    const same = gpuTexts.length > 0 && cpuRun.ok && gpuNorm === cpuNorm;
    const stable = gpuTexts.length === 0 ? false : gpuTexts.every((t) => norm(t) === gpuNorm);
    rows.push({
      wav: path.basename(wav),
      bytes: fs.statSync(wav).size,
      mtime: fs.statSync(wav).mtime.toISOString(),
      sidecar: side ? {
        kind: side.kind, source: side.source, audio_ms: side.audio_ms,
        preview_chars: side.preview_chars, final_chars: side.final_chars,
        preview_text: side.preview_text, final_text: side.final_text,
      } : null,
      gpu: { state: gpuState, okRuns: gpuTexts.length, loops: LOOPS, text: gpuText, text_chars: gpuNorm.length, distinct: [...new Set(gpuTexts)], error: gpuError || '' },
      cpu: { text: cpuText, text_chars: cpuNorm.length, error: cpuRun.ok ? '' : (cpuRun.error || 'parse failed') },
      sameText: same,
      gpuStable: stable,
    });
  }
  const summary = {
    exe: EXE,
    samplePath,
    generatedAt: new Date().toISOString(),
    loops: LOOPS,
    samples: rows.length,
    allSame: rows.length > 0 && rows.every((r) => r.sameText),
    allGpuStable: rows.length > 0 && rows.every((r) => r.gpuStable),
    rows,
  };
  fs.writeFileSync(path.join(OUT, 'result.json'), JSON.stringify(summary, null, 2));
  for (const r of rows) {
    const side = r.sidecar ? ` sidecar(preview=${r.sidecar.preview_chars},final=${r.sidecar.final_chars})` : '';
    console.log(`\n[${r.wav}]${side} gpu_state=${r.gpu.state} loops=${r.gpu.okRuns}/${LOOPS} same=${r.sameText} stable=${r.gpuStable}`);
    console.log(`  GPU(${r.gpu.text_chars}): ${r.gpu.text}${r.gpu.error ? ' ERR=' + r.gpu.error : ''}`);
    console.log(`  CPU(${r.cpu.text_chars}): ${r.cpu.text}${r.cpu.error ? ' ERR=' + r.cpu.error : ''}`);
    if (r.gpu.distinct && r.gpu.distinct.length > 1) console.log(`  GPU distinct: ${JSON.stringify(r.gpu.distinct)}`);
  }
  console.log(`\nBUG110_REPLAY ${summary.allSame && summary.allGpuStable ? 'PASS' : 'FAIL'} samples=${rows.length} loops=${LOOPS} allSame=${summary.allSame} gpuStable=${summary.allGpuStable}`);
  fs.writeFileSync(path.join(OUT, 'last-summary.txt'), `exe=${EXE}\nsamples=${rows.length}\nallSame=${summary.allSame}\nallGpuStable=${summary.allGpuStable}\n`);
  process.exit(summary.allSame && summary.allGpuStable ? 0 : 1);
}
main();
