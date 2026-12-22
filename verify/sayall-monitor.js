// 对照监测：实时看 SayAll（无线麦）普通键/语音会话事件 + Voicelet 热键/录音/定稿事件。
// 用法：
//   node verify/sayall-monitor.js         持续监听（Ctrl+C 退出）
//   node verify/sayall-monitor.js --once  只打印最近两条日志里的相关事件后退出
// 只读日志，不修改 SayAll 或 Voicelet；日志路径可用 SAYALL_LOG / VOICELET_LOG 覆盖。
const fs = require('fs');
const path = require('path');

const ROOT = path.resolve(__dirname, '..');
const SAYALL = process.env.SAYALL_LOG || path.join(process.env.LOCALAPPDATA || '', 'SayAll', 'Logs', 'sayall-diagnostic.log');
const VOICE = process.env.VOICELET_LOG || path.join(ROOT, 'app', 'data', 'logs', 'voicelet.log');
const ONCE = process.argv.includes('--once');
const TAIL_BYTES = 96 * 1024;

function pad(n, w = 2) { return String(n).padStart(w, '0'); }
function localClock(iso) {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return '';
  return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}.${pad(d.getMilliseconds(), 3)}`;
}
function field(line, name) {
  const m = line.match(new RegExp(`(?:^|\\s)${name}=([^\\s]+)`));
  return m ? m[1] : '';
}
function previewBytes(line) {
  const m = line.match(/preview=\[([^\]]*)\]/);
  if (!m) return '';
  return m[1].trim().split(/\s+/).filter(Boolean).join(' ');
}

// SayAll 诊断行：只挑会话/按键/停止/普通键相关，丢掉心跳和重复的 priority 日志。
function parseSayAll(line) {
  const ts = line.slice(0, 24);
  const clock = localClock(ts);
  if (!clock) return null;
  if (line.includes('voice_attempt')) {
    return `[${clock}] SayAll voice_attempt session=${field(line, 'session')} tool=${field(line, 'tool')} path=${field(line, 'path')} owner=${field(line, 'voice_owner')}`;
  }
  if (line.includes('chord_press')) {
    return `[${clock}] SayAll chord_press result=${field(line, 'result')} path=${field(line, 'path')} usage=${field(line, 'usage')}`;
  }
  if (line.includes('chord_release')) {
    return `[${clock}] SayAll chord_release result=${field(line, 'result')} source=${field(line, 'source')} reason=${field(line, 'reason')}`;
  }
  if (line.includes('voice_key_etw')) return `[${clock}] SayAll 语音键 F5 ${field(line, 'seen')}`;
  if (line.includes('component=gatt') && line.includes('event=packet')) {
    const pv = previewBytes(line);
    if (!pv) return null;
    const first = parseInt(pv.split(' ')[0], 16);
    if (first === 0x04) return `[${clock}] SayAll 遥控器 START 帧 [${pv}]`;
    if (first === 0x00) return `[${clock}] SayAll 遥控器 STOP 帧 [${pv}]`;
    if (first === 0x0e && field(line, 'direction') === 'T') return null; // MIC_EXTEND 心跳，省略
    return null;
  }
  if (line.includes('etw_ordinary') && line.includes(' edge ')) {
    const down = field(line, 'down') === 'true';
    return `[${clock}] SayAll 普通键 ${field(line, 'button')} ${down ? '按下' : '松开'} (usage=${field(line, 'usage')})`;
  }
  if (line.includes('map_fire')) {
    return `[${clock}] SayAll 普通键触发 button=${field(line, 'button')} trigger=${field(line, 'trigger')} action=${field(line, 'action')} chord=${field(line, 'chord')}`;
  }
  if (line.includes('usage_stats') && line.includes('voice_finish')) {
    return `[${clock}] SayAll voice_finish duration_ms=${field(line, 'duration_ms')}`;
  }
  if (line.includes('usage_stats') && line.includes('voice_begin')) {
    return `[${clock}] SayAll voice_begin`;
  }
  if (line.includes('stuck_modifier')) {
    return `[${clock}] SayAll 松开保险 stuck_modifier source=${field(line, 'source')} key=${field(line, 'key')} sent=${field(line, 'sent')} reason=${field(line, 'reason')}`;
  }
  if (line.includes('audio_stall') || line.includes('stream_replaced')) {
    return `[${clock}] SayAll 异常收尾 ${line.slice(line.indexOf('voice_session')).slice(0, 180)}`;
  }
  return null;
}

function parseVoicelet(line) {
  const clockM = line.match(/\[(\d\d:\d\d:\d\d)\]/);
  if (!clockM) return null;
  const c = clockM[1];
  if (line.includes('[hotkey] DOWN ')) return `[${c}] Voicelet 热键 DOWN ${line.slice(line.indexOf('[hotkey] DOWN ')).trim()}`;
  if (line.includes('[hotkey] UP ')) return `[${c}] Voicelet 热键 UP ${line.slice(line.indexOf('[hotkey] UP ')).trim()}`;
  if (line.includes('trigger StartRec')) return `[${c}] Voicelet StartRec`;
  if (line.includes('trigger StopRec')) return `[${c}] Voicelet StopRec`;
  if (line.includes('[hotkey] 松开确认')) return `[${c}] Voicelet ${line.slice(line.indexOf('[hotkey] 松开确认')).trim()}`;
  if (line.includes('判假 UP')) return `[${c}] Voicelet 判假 UP → 继续录音`;
  if (line.includes('[utterance]')) return `[${c}] Voicelet ${line.slice(line.indexOf('[utterance]')).trim().slice(0, 200)}`;
  if (line.includes('[gate]')) return `[${c}] Voicelet ${line.slice(line.indexOf('[gate]')).trim().slice(0, 200)}`;
  if (line.includes('预览定稿')) return `[${c}] Voicelet ${line.slice(line.indexOf('预览定稿')).trim().slice(0, 120)}`;
  if (line.includes('识别完成')) return `[${c}] Voicelet ${line.slice(line.indexOf('识别完成')).trim().slice(0, 160)}`;
  return null;
}

function splitLogLines(chunk) {
  // Voicelet 的日志偶尔把两行拼在同一物理行（多写者），在第二个 [HH:mm:ss] 前拆开。
  const out = [];
  for (const raw of chunk.split(/\r?\n/)) {
    if (!raw.trim()) continue;
    const parts = raw.split(/(?=\[\d\d:\d\d:\d\d\] )/);
    out.push(...parts);
  }
  return out;
}

function readTail(file, fn, tailBytes) {
  let text;
  try {
    const st = fs.statSync(file);
    const fd = fs.openSync(file, 'r');
    try {
      const start = Math.max(0, st.size - tailBytes);
      const buf = Buffer.alloc(st.size - start);
      fs.readSync(fd, buf, 0, buf.length, start);
      text = buf.toString('utf8');
    } finally { fs.closeSync(fd); }
  } catch (e) {
    console.error(`读取失败 ${file}: ${e.message}`);
    return null;
  }
  return splitLogLines(text).map(fn).filter(Boolean);
}

function follow(file, fn) {
  let pos = 0;
  let buf = '';
  try { pos = fs.statSync(file).size; } catch (_) {}
  console.log(`\n[监听] ${file}`);
  fs.watchFile(file, { interval: 250 }, (curr, prev) => {
    if (curr.mtimeMs === prev.mtimeMs) return;
    let size = curr.size;
    if (size < pos) { pos = 0; buf = ''; console.log('[日志已截断/重建]'); }
    if (size === pos) return;
    let chunk = '';
    try {
      const len = size - pos;
      const fd = fs.openSync(file, 'r');
      try {
        const b = Buffer.alloc(len);
        fs.readSync(fd, b, 0, len, pos);
        chunk = b.toString('utf8');
      } finally { fs.closeSync(fd); }
      pos = size;
    } catch (e) { return; }
    buf += chunk;
    const lines = buf.split(/\r?\n/);
    buf = lines.pop() || '';
    for (const raw of lines) {
      if (!raw.trim()) continue;
      for (const l of raw.startsWith('2026-') ? [raw] : raw.split(/(?=\[\d\d:\d\d:\d\d\] )/)) {
        const msg = fn(l);
        if (msg) console.log(msg);
      }
    }
  });
}

console.log('SayAll 日志:', SAYALL);
console.log('Voicelet 日志:', VOICE);
console.log('说明: 只读两边日志做时间线对照；不修改任何程序或设置。');
if (!fs.existsSync(SAYALL)) console.error('找不到 SayAll 日志（开启 SayAll 诊断日志后重试）');
if (!fs.existsSync(VOICE)) console.error('找不到 Voicelet 日志');
const sa = fs.existsSync(SAYALL) ? readTail(SAYALL, parseSayAll, TAIL_BYTES) : [];
const vo = fs.existsSync(VOICE) ? readTail(VOICE, parseVoicelet, TAIL_BYTES) : [];
console.log('\n=== SayAll 最近事件（日志尾部） ===');
console.log((sa || []).slice(-12).join('\n') || '（无相关事件）');
console.log('\n=== Voicelet 最近事件（日志尾部） ===');
console.log((vo || []).slice(-12).join('\n') || '（无相关事件）');
if (ONCE) process.exit(0);
follow(SAYALL, parseSayAll);
follow(VOICE, parseVoicelet);
process.on('SIGINT', () => process.exit(0));
