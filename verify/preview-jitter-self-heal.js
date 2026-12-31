// 预览文字抖动“自整”脚本（BUG-130，2027-01-01；已接入 verify/run-all.ps1 的 G0：每次测试必跑）
//
// 做什么：
//   1. 先跑 verify/preview-scroll-stability-check.js（真实 headless Edge；DSF 1 / 1.25 / 1.5；
//      单行静止+逐字追加、4~5 行滚动静止+追加、终稿；断言旧字不动/无旧字动画、只有末尾最新 3 字抖+5 字加粗、
//      scrollTop 只按行号走）。
//   2. 通过 → 直接过，不改任何文件。
//   3. 不通过（抖了）→ 自动修 app/ui/preview.html：
//        · .txt-window 加 overflow-anchor:none
//        · 加 .txt-slack 6px 不可见缓冲、#txtWindow 末尾挂上该元素
//        · syncTextScroll()：只按行号定位滚动（total>3 ? (total-3)*lineH : 0），绝不读 scrollHeight
//        · reportHeight() 的 50ms 回调和 renderFinal() 改走 syncTextScroll()
//      → 复测；通过即结束（并备份修前文件）。
//   4. 若失败项像“流式文字层/动效层”问题（抖动字不是末尾 3 字、加粗不对、旧字还被播入场动画等），
//      再用 .rare-ui/preview-build 重新构建并内联流式文字包，补一次滚动修复后复测。
//   5. 仍不通过 → 把本次自动改动回滚原样、保留备份、退出码 1 并列出具体失败项（不写假通过）。
//
// 注意：只改源文件 app/ui/preview.html；正在运行的 voicelet 需重启才会加载新预览页（本脚本不重启用户程序）。
// 用法：node verify/preview-jitter-self-heal.js
const { spawnSync } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const PREVIEW = path.join(ROOT, 'app/ui/preview.html');
const CHECK = path.join(ROOT, 'verify/preview-scroll-stability-check.js');
const OUT = path.join(ROOT, '_tmp/preview-jitter-self-heal');
const CHECK_OUT = path.join(OUT, 'check-out');
const BACKUP_DIR = path.join(ROOT, 'app/backup');

function stamp() {
  const d = new Date();
  const p = (n) => String(n).padStart(2, '0');
  return `${d.getFullYear()}${p(d.getMonth() + 1)}${p(d.getDate())}-${p(d.getHours())}${p(d.getMinutes())}${p(d.getSeconds())}`;
}

function runCheck(tag) {
  fs.mkdirSync(OUT, { recursive: true });
  fs.rmSync(CHECK_OUT, { recursive: true, force: true });
  fs.mkdirSync(CHECK_OUT, { recursive: true });
  const t0 = Date.now();
  const r = spawnSync(process.execPath, [CHECK], {
    cwd: ROOT,
    encoding: 'utf8',
    timeout: 240000,
    env: { ...process.env, PREVIEW_SCROLL_OUT: CHECK_OUT },
  });
  const sec = ((Date.now() - t0) / 1000).toFixed(1);
  let result = null;
  try {
    result = JSON.parse(fs.readFileSync(path.join(CHECK_OUT, 'result.json'), 'utf8'));
  } catch (_) {}
  fs.writeFileSync(path.join(OUT, `check-${tag}.log`), (r.stdout || '') + '\n' + (r.stderr || ''), 'utf8');
  return { exit: r.status, ok: r.status === 0 && !!result && result.ok === true, result, stdout: r.stdout || '', stderr: r.stderr || '', sec };
}

function backupPreview(tag) {
  fs.mkdirSync(BACKUP_DIR, { recursive: true });
  const file = path.join(BACKUP_DIR, `preview-before-selfheal-${tag}.html`);
  fs.copyFileSync(PREVIEW, file);
  return file;
}

const SYNC_FN = `  // 滚动只按整行数定位（抖动自整脚本会恢复这段）：行高 22.275px 是小数，末尾 3 字抖动的 transform
  // 会把可滚动区域临时撑大 ~1px；若用 scrollTop=scrollHeight 滚到底，旧字会被整体顶上去 1px 再弹回（BUG-130）。
  function syncTextScroll(){
    var lineH=parseFloat(getComputedStyle(txt).lineHeight)||22.275;
    var contentH=txt.getBoundingClientRect().height||0;
    var total=Math.max(1,Math.ceil(contentH/lineH-0.01));
    var vis=Math.min(3,total);
    txtWindow.style.height=(lineH*vis)+'px';
    txtWindow.scrollTop=total>3?(total-3)*lineH:0;
  }
`;

const REPORT_FN = `  function reportHeight(){
    updateNoText();
    if(heightTimer) return;
    heightTimer=setTimeout(function(){
      updateNoText();
      heightTimer=null;
      syncTextScroll();
    },50);
  }
`;

/** 只做 BUG-130 已证实的根因修复：把“按 scrollHeight 滚动”改成“按行号滚动 + 底部缓冲”。幂等。 */
function repairScroll(html) {
  let h = html;
  const notes = [];

  // 1) CSS：.txt-window 关掉浏览器滚动锚定
  if (!/\.txt-window\s*\{[^}]*overflow-anchor\s*:\s*none/.test(h)) {
    const re = /(\.txt-window\s*\{[^}]*?)\}/;
    if (re.test(h)) {
      h = h.replace(re, (m, p1) => p1.replace(/\s+$/, '') + ';overflow-anchor:none}');
      notes.push('CSS .txt-window 加 overflow-anchor:none');
    }
  }

  // 2) CSS：.txt-slack 6px 缓冲
  if (!/\.txt-slack\s*\{/.test(h)) {
    const m = h.match(/\.txt\s*\{[^}]*\}/);
    if (m) {
      h = h.replace(m[0], m[0] + '\n  .txt-slack{display:block;height:6px;pointer-events:none}');
      notes.push('CSS 加 .txt-slack(6px 缓冲)');
    }
  }

  // 3) HTML：#txtWindow 末尾挂 .txt-slack
  const lineMatch = h.match(/^.*id="txtWindow".*$/m);
  if (lineMatch && !lineMatch[0].includes('txt-slack')) {
    const next = lineMatch[0].replace(/(<span class="pv-legacy"><\/span><\/div>)<\/div>/, '$1<div class="txt-slack" aria-hidden="true"></div></div>');
    if (next !== lineMatch[0]) {
      h = h.replace(lineMatch[0], next);
      notes.push('HTML #txtWindow 末尾加 .txt-slack');
    }
  }

  // 4) JS：syncTextScroll()
  if (!/function\s+syncTextScroll\s*\(/.test(h) && h.includes('  function reportHeight(){')) {
    h = h.replace('  function reportHeight(){', SYNC_FN + '  function reportHeight(){');
    notes.push('JS 加 syncTextScroll()');
  }

  // 5) JS：reportHeight 归一成按行滚动（修复旧版按 scrollHeight 滚到底的写法）
  const rh = /(^|\n)  function reportHeight\(\)\{[\s\S]*?\n  \}\n/;
  const m = h.match(rh);
  if (m) {
    const cur = m[0].replace(/^\n/, '') + '\n';
    if (cur !== REPORT_FN) {
      h = h.replace(rh, (all, lead) => lead + REPORT_FN);
      notes.push('JS reportHeight 改为 syncTextScroll()');
    }
  }

  // 6) JS：其余 scrollTop = scrollHeight（renderFinal 等）一并改成按行滚动
  const before = h;
  h = h.replace(/txtWindow\.scrollTop\s*=\s*txtWindow\.scrollHeight\s*;?/g, 'syncTextScroll();');
  if (h !== before) notes.push('JS 旧的 scrollTop=scrollHeight 改为 syncTextScroll()');

  return { html: h, notes };
}

function rebuildStreamBundle() {
  const buildDir = path.join(ROOT, '.rare-ui/preview-build');
  const vite = path.join(buildDir, 'node_modules/vite/bin/vite.js');
  const inline = path.join(buildDir, 'scripts/inline-into-preview.mjs');
  if (!fs.existsSync(vite) || !fs.existsSync(inline)) return { ok: false, message: '没有可用的 .rare-ui/preview-build（缺 vite 或内联脚本），跳过重建' };
  const b = spawnSync(process.execPath, [vite, 'build'], { cwd: buildDir, encoding: 'utf8', timeout: 180000 });
  if (b.status !== 0) return { ok: false, message: 'vite build 失败：' + ((b.stderr || b.stdout || '').trim().slice(-300)) };
  const i = spawnSync(process.execPath, [inline], { cwd: buildDir, encoding: 'utf8', timeout: 60000 });
  if (i.status !== 0) return { ok: false, message: '内联进 preview.html 失败：' + ((i.stderr || i.stdout || '').trim().slice(-300)) };
  return { ok: true, message: ((i.stdout || '') + (b.stdout || '')).trim().slice(-200) };
}

function main() {
  const log = [];
  const say = (s) => { console.log(s); log.push(s); };
  fs.mkdirSync(OUT, { recursive: true });
  say('== 预览文字抖动自整检查（BUG-130）==');

  const original = fs.readFileSync(PREVIEW, 'utf8');
  let touched = false;
  let backupFile = '';
  const finish = (code, report) => {
    fs.writeFileSync(path.join(OUT, 'report.json'), JSON.stringify(report, null, 2), 'utf8');
    fs.writeFileSync(path.join(OUT, 'report.txt'), log.join('\n') + '\n', 'utf8');
    process.exitCode = code;
  };

  // 第一次：测现状
  let r = runCheck('before');
  if (r.ok) {
    say(`[通过] 预览文字没有整排抖：旧字全部静止、只有末尾最新 3 字轻抖 + 5 字加粗（${r.sec}s）。无需修复。`);
    return finish(0, { ok: true, action: 'none', checked: ['单行', '4-5行滚动', '终稿', 'DSF 1/1.25/1.5'], failures: [] });
  }
  if (!r.result) {
    say(`[失败·检查本身没跑成] exit=${r.exit}（${r.sec}s），未改任何文件。stderr: ${(r.stderr || '').trim().slice(-300)}`);
    return finish(2, { ok: false, action: 'harness-error', exit: r.exit, stderr: r.stderr });
  }

  const fails = r.result.failures || [];
  say(`[发现抖动] 失败 ${fails.length} 项（${r.sec}s）：${fails.slice(0, 6).join('；')}${fails.length > 6 ? ' …' : ''}`);
  say('→ 开始自动修 app/ui/preview.html …');

  // 自动修 1：滚动根因补丁
  let rep = repairScroll(original);
  if (rep.html !== original) {
    backupFile = backupPreview(stamp());
    fs.writeFileSync(PREVIEW, rep.html, 'utf8');
    touched = true;
    say(`  · 已写入修复：${rep.notes.join('；')}（备份 ${path.basename(backupFile)}）`);
  } else {
    say('  · 滚动根因补丁看起来已在文件里（或页面结构已变），先复测确认');
  }
  r = runCheck('after-repair');
  if (r.ok) {
    say(`[已自动修复] 复测通过（${r.sec}s）。${rep.html !== original ? '修改：' + rep.notes.join('；') : '无需改文件'}。`);
    say('  提醒：正在运行的 Voicelet 需重启才会加载新预览页。');
    return finish(0, { ok: true, action: rep.html !== original ? 'repaired-scroll' : 'none-after-retest', notes: rep.notes, backup: backupFile ? path.basename(backupFile) : '' });
  }
  const fails2 = (r.result && r.result.failures) || [];
  say(`  · 复测仍失败 ${fails2.length} 项`);

  // 自动修 2：若像流式文字层/动效层问题（不是滚动），重建并内联 Rare UI 流式文字包
  const layerLike = fails2.some((f) => /jitter|加粗|旧字上有动画|旧字带入场动画|加粗不是末尾/.test(f));
  if (layerLike) {
    say('  · 失败项像流式文字层/动效层问题，尝试用 .rare-ui/preview-build 重建并内联流式文字包 …');
    const b = rebuildStreamBundle();
    say('  · ' + (b.ok ? '重建成功：' + b.message : b.message));
    if (b.ok) {
      touched = true;
      const afterBuild = fs.readFileSync(PREVIEW, 'utf8');
      const rr = repairScroll(afterBuild);
      if (rr.html !== afterBuild) {
        backupFile = backupFile || backupPreview(stamp());
        fs.writeFileSync(PREVIEW, rr.html, 'utf8');
        say('  · 重建后再补一次滚动修复：' + rr.notes.join('；'));
      }
      r = runCheck('after-rebuild');
      if (r.ok) {
        say(`[已自动修复] 重建流式文字包 + 复测通过（${r.sec}s）。`);
        say('  提醒：正在运行的 Voicelet 需重启才会加载新预览页。');
        return finish(0, { ok: true, action: 'repaired-rebuild', notes: rep.notes, backup: backupFile ? path.basename(backupFile) : '' });
      }
    }
  }

  // 仍失败：回滚本次自动改动，保留备份，1 退出（不假通过）
  const finalFails = (r.result && r.result.failures) || fails2;
  if (touched) {
    fs.writeFileSync(PREVIEW, original, 'utf8');
    say(`  · 自动修复没解决，已把 app/ui/preview.html 回滚到本次运行前（备份保留：${backupFile ? path.basename(backupFile) : ''}）`);
  }
  say(`[需要人工] 自动修后仍有 ${finalFails.length} 项失败；未通过，不写假通过：`);
  for (const f of finalFails.slice(0, 12)) say('  - ' + f);
  if (finalFails.length > 12) say(`  - …… 共 ${finalFails.length} 项（完整见 ${path.relative(ROOT, path.join(CHECK_OUT, 'result.json')).replace(/\\/g, '/')}）`);
  return finish(1, { ok: false, action: touched ? 'rolled-back' : 'failed', notes: rep.notes, failures: finalFails.slice(0, 40), failureCount: finalFails.length, backup: backupFile ? path.basename(backupFile) : '' });
}

try {
  main();
} catch (e) {
  console.error('PREVIEW_JITTER_SELF_HEAL_ERR', (e && e.stack) || String(e));
  process.exitCode = 1;
}
