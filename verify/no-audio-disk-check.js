// 隐私门禁：用户音频不得落盘。
// 1) 生产代码里不得出现写 WAV 的函数或（启动清理与模型自带测试夹具 zh.wav 之外的）.wav 路径；
// 2) 运行时数据目录 app/data 不得残留音频或拒稿文本留样；
// 3) 系统临时目录不得残留旧版识别过程产生的 WAV。
const fs = require('fs');
const os = require('os');
const path = require('path');

const ROOT = path.resolve(__dirname, '..');
const fails = [];

function stripComments(src) {
  return src.replace(/\/\*[\s\S]*?\*\//g, '').replace(/\/\/[^\n]*/g, '');
}

function productionSource(file) {
  let src = stripComments(fs.readFileSync(file, 'utf8'));
  const testAt = src.search(/#\[cfg\(test\)\]/);
  if (testAt >= 0) src = src.slice(0, testAt);
  // 启动清理旧版遗留的函数里按名字匹配旧录音，不属于写盘。
  const cleanupAt = src.indexOf('fn is_legacy_audio_artifact');
  if (cleanupAt >= 0) {
    const mainAt = src.indexOf('\nfn main()', cleanupAt);
    if (mainAt > cleanupAt) src = src.slice(0, cleanupAt) + src.slice(mainAt);
  }
  return src;
}

function checkSourceTree(dir) {
  if (!fs.existsSync(dir)) return;
  for (const ent of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, ent.name);
    if (ent.isDirectory()) checkSourceTree(p);
    else if (ent.isFile() && p.endsWith('.rs')) {
      const src = productionSource(p);
      const rel = path.relative(ROOT, p);
      if (/\bwrite_wav\b/.test(src)) fails.push(`${rel}: 生产代码含 write_wav`);
      // 只允许读取模型自带的 zh.wav 夹具；其余 .wav 路径一律视为回归。
      const rest = src.replace(/\.join\("zh\.wav"\)/g, '');
      const refs = [...rest.matchAll(/\.wav\b/g)];
      if (refs.length) fails.push(`${rel}: 生产代码出现非 zh.wav 夹具的 .wav 路径 ${refs.length} 处`);
    }
  }
}

function checkAudioDir(dir, label) {
  if (!fs.existsSync(dir)) return;
  for (const ent of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, ent.name);
    if (ent.isDirectory()) { checkAudioDir(p, label); continue; }
    const n = ent.name.toLowerCase();
    const audio = /\.(wav|pcm|mp3|m4a|ogg|flac)$/.test(n);
    const legacy = /^rejected-.*\.(wav|json)$/.test(n) || n === 'last.wav' || n === 'pipeline.wav';
    if (audio || legacy) fails.push(`${label}: 残留音频/留样文件 ${path.relative(ROOT, p)}`);
  }
}

checkSourceTree(path.join(ROOT, 'src'));
for (const c of fs.readdirSync(path.join(ROOT, 'crates'), { withFileTypes: true })) {
  if (c.isDirectory()) checkSourceTree(path.join(ROOT, 'crates', c.name, 'src'));
}
checkAudioDir(path.join(ROOT, 'app', 'data'), 'app/data');
checkAudioDir(path.join(ROOT, 'data'), 'data');

const tmp = os.tmpdir();
for (const ent of fs.readdirSync(tmp, { withFileTypes: true })) {
  const n = ent.name.toLowerCase();
  if (ent.isFile() && ((n.startsWith('minivoco-textnorm-') || n.startsWith('voicelet-long-')) && n.endsWith('.wav'))) {
    fails.push(`系统临时目录残留旧版识别 WAV：${ent.name}`);
  }
}

if (fails.length) {
  console.log('NO_AUDIO_DISK_FAIL');
  for (const f of fails) console.log('FAIL ' + f);
  process.exit(1);
}
console.log('NO_AUDIO_DISK_PASS');
