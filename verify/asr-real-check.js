const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const STAGE = path.join(ROOT, '_tmp/verify-stage');
const EXE = path.join(STAGE, 'voicelet.exe');
const MODELS = path.join(ROOT, 'models');
const QWEN = path.join(MODELS, 'sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25');
const WAVS = path.join(QWEN, 'test_wavs');
const TRANSCRIPT = path.join(WAVS, 'transcript.txt');
const OUT = path.join(ROOT, 'docs/evidence/2026-11-28-qwen-firered-real');
const ENGINES = (process.env.ENGINES || 'qwen').split(',').map((s) => s.trim()).filter(Boolean);
const TARGETS = (process.env.TARGETS || 'fast1.wav,f1_noise.wav').split(',').map((s) => s.trim()).filter(Boolean);

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
function norm(s) {
  return String(s || '').toLowerCase().replace(/[^\p{L}\p{N}]/gu, '');
}
function lev(a, b) {
  a = Array.from(norm(a));
  b = Array.from(norm(b));
  const n = a.length;
  const m = b.length;
  if (!n) return m;
  if (!m) return n;
  let prev = Array.from({ length: m + 1 }, (_, i) => i);
  for (let i = 1; i <= n; i++) {
    const cur = [i];
    for (let j = 1; j <= m; j++) {
      cur[j] = Math.min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
    }
    prev = cur;
  }
  return prev[m];
}
function cer(expected, actual) {
  const e = norm(expected);
  const a = norm(actual);
  return { expectedChars: Array.from(e).length, actualChars: Array.from(a).length, distance: lev(expected, actual), cer: e ? lev(expected, actual) / Array.from(e).length : null };
}
function transcriptMap() {
  const map = new Map();
  for (const line of fs.readFileSync(TRANSCRIPT, 'utf8').split(/\r?\n/)) {
    const m = line.match(/^(\S+\.wav)\s+(.+)$/);
    if (m) map.set(m[1], m[2].trim());
  }
  return map;
}
function runOne(engine, wavName, expected) {
  const cfgPath = path.join(STAGE, 'config.json');
  const cfg = JSON.parse(fs.readFileSync(cfgPath, 'utf8'));
  cfg.settings.engine = engine;
  cfg.settings.mdir = '';
  fs.writeFileSync(cfgPath, JSON.stringify(cfg, null, 2));
  const outPath = path.join(OUT, `${engine}-${wavName.replace(/\.wav$/, '')}.json`);
  const wav = path.join(WAVS, wavName);
  return new Promise((resolve) => {
    const child = spawn(EXE, [`--textnorm-test=${wav}`, `--textnorm-out=${outPath}`], { cwd: STAGE, windowsHide: true });
    let stdout = '';
    let stderr = '';
    let done = false;
    const timer = setTimeout(() => {
      if (done) return;
      done = true;
      try { child.kill(); } catch (_) {}
      resolve({ engine, wav: wavName, ok: false, error: 'timeout 90s' });
    }, 90000);
    child.stdout.on('data', (d) => { stdout += d.toString(); });
    child.stderr.on('data', (d) => { stderr += d.toString(); });
    child.on('close', (code) => {
      if (done) return;
      done = true;
      clearTimeout(timer);
      let parsed = null;
      try {
        if (fs.existsSync(outPath)) parsed = JSON.parse(fs.readFileSync(outPath, 'utf8'));
      } catch (_) {}
      if (!parsed) {
        const lines = stdout.split(/\r?\n/).filter((l) => l.trim().startsWith('{'));
        if (lines.length) { try { parsed = JSON.parse(lines[lines.length - 1]); } catch (_) {} }
      }
      if (!parsed) {
        resolve({ engine, wav: wavName, ok: false, exit: code, error: 'no JSON result', stdout: stdout.slice(-500), stderr: stderr.slice(-500) });
        return;
      }
      const score = parsed.raw ? cer(expected, parsed.raw) : null;
      resolve({ engine, wav: wavName, ok: !parsed.rejected, exit: code, expected, ...parsed, score });
    });
  });
}

(async () => {
  if (!fs.existsSync(EXE)) throw new Error('missing stage exe: run verify/_stage-voicelet.ps1 -Engine qwen');
  fs.mkdirSync(OUT, { recursive: true });
  const map = transcriptMap();
  const fireDir = fs.readdirSync(MODELS).find((d) => /fire-red-asr/i.test(d));
  const results = [];
  for (const engine of ENGINES) {
    if (engine === 'firered' && !fireDir) {
      results.push({ engine, ok: false, error: 'FireRed model not installed' });
      continue;
    }
    for (const wav of TARGETS) {
      const expected = map.get(wav);
      if (!expected) { results.push({ engine, wav, ok: false, error: 'no transcript' }); continue; }
      console.log(`RUN ${engine} ${wav}`);
      const r = await runOne(engine, wav, expected);
      results.push(r);
      console.log(JSON.stringify({ engine, wav, ok: r.ok, ms: r.ms, cer: r.score && r.score.cer, error: r.error, rejected: r.rejected }));
    }
  }
  const summary = {
    generatedAt: new Date().toISOString(),
    engines: ENGINES,
    targets: TARGETS,
    fireRedInstalled: !!fireDir,
    ok: results.every((r) => r.ok),
    results,
  };
  fs.writeFileSync(path.join(OUT, 'summary.json'), JSON.stringify(summary, null, 2));
  console.log(JSON.stringify({ ok: summary.ok, count: results.length, fireRedInstalled: summary.fireRedInstalled }));
  if (!summary.ok) process.exitCode = 1;
})().catch((e) => { console.error('ASR_REAL_CHECK_ERR', e && e.stack || String(e)); process.exit(1); });
