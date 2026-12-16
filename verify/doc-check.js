// Documentation consistency check for the dev-first roadmap.
// No dependencies, read-only.
const fs = require('fs');
const path = require('path');

const ROOT = path.resolve(__dirname, '..');
const errors = [];
const warnings = [];

const has = (p) => fs.existsSync(path.join(ROOT, p));
const ROOT_DOCS = ['README.md', 'CHANGELOG.md', 'AGENTS.md', '操作规范.md', '项目跟踪.md', 'BUG记录表.md'].filter(has);
const ADR = 'docs/adr/ADR-012-dev-version-before-release-engineering.md';
const DEFERRED = 'docs/architecture/voicelet-shipping/installer-deferred-design.md';
const CHECKED_FILES = [
  ...ROOT_DOCS,
  ADR,
  DEFERRED,
  'docs/README.md',
  'docs/evidence/README.md'
].filter(has);

function walk(dir, out = []) {
  for (const ent of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, ent.name);
    if (ent.isDirectory()) walk(p, out);
    else if (ent.isFile() && ent.name.endsWith('.md')) out.push(p);
  }
  return out;
}

function stripCodeBlocks(text) {
  return text.replace(/```[\s\S]*?```/g, '').replace(/`[^`\n]*`/g, '');
}

function relativeLinks(file) {
  const abs = path.join(ROOT, file);
  if (!fs.existsSync(abs)) return [];
  const text = stripCodeBlocks(fs.readFileSync(abs, 'utf8'));
  const links = [];
  const re = /\[[^\]]*\]\(([^)\s]+)(?:\s+"[^"]*")?\)/g;
  let m;
  while ((m = re.exec(text))) {
    let target = m[1].trim();
    if (!target || target.startsWith('#')) continue;
    if (/^(https?:|mailto:|data:|tel:)/i.test(target)) continue;
    if (target.startsWith('<') && target.endsWith('>')) target = target.slice(1, -1);
    target = target.split('#')[0].split('?')[0];
    if (!target) continue;
    try { target = decodeURIComponent(target); } catch (_) {}
    links.push({ target, line: text.slice(0, m.index).split('\n').length });
  }
  return links;
}

function checkLinks() {
  const files = [...new Set([
    ...ROOT_DOCS,
    ...walk(path.join(ROOT, 'docs')).map((p) => path.relative(ROOT, p))
  ])];
  let count = 0;
  for (const file of files) {
    for (const { target, line } of relativeLinks(file)) {
      count++;
      const clean = target.replace(/\\/g, '/');
      const resolved = clean.startsWith('/')
        ? path.join(ROOT, clean.replace(/^\/+/, ''))
        : path.resolve(path.dirname(path.join(ROOT, file)), clean);
      if (!fs.existsSync(resolved)) {
        errors.push(`${file}:${line} broken link -> ${target}`);
      }
    }
  }
  return count;
}

function checkPlaceholders() {
  for (const file of CHECKED_FILES) {
    const abs = path.join(ROOT, file);
    if (!fs.existsSync(abs)) { errors.push(`missing file: ${file}`); continue; }
    const text = fs.readFileSync(abs, 'utf8');
    if (/\bTODO\b|\bTBD\b|<待|\{\{/.test(text)) {
      errors.push(`${file}: placeholder token found (TODO/TBD/<待/{{)`);
    }
  }
}

function checkSingleTable() {
  if (!has('项目跟踪.md')) return [];
  const files = [...new Set([
    ...ROOT_DOCS,
    ...walk(path.join(ROOT, 'docs')).map((p) => path.relative(ROOT, p))
  ])];
  const hits = [];
  for (const file of files) {
    const text = fs.readFileSync(path.join(ROOT, file), 'utf8');
    const n = (text.match(/^\|\s*顺序\s*\|\s*阶段\s*\|/gm) || []).length;
    if (n) hits.push({ file, n });
  }
  if (hits.length !== 1) {
    errors.push(`expected exactly one "| 顺序 | 阶段 |" table, got ${JSON.stringify(hits)}`);
  } else if (hits[0].file !== '项目跟踪.md' || hits[0].n !== 1) {
    errors.push(`progress table must be single and in 项目跟踪.md, got ${JSON.stringify(hits)}`);
  }
  return hits;
}

function checkADR() {
  const p = path.join(ROOT, ADR);
  if (!fs.existsSync(p)) return true;
  const text = fs.readFileSync(p, 'utf8');
  for (const s of ['- 状态：accepted', '## 背景', '## 决策', '## 后果', '## 未决', '## 回滚']) {
    if (!text.includes(s)) errors.push(`ADR missing "${s}"`);
  }
  if (has('项目跟踪.md')) {
    const tracker = fs.readFileSync(path.join(ROOT, '项目跟踪.md'), 'utf8');
    if (!/\|\s*ADR-012\s*\|/.test(tracker)) errors.push('项目跟踪.md missing ADR-012 row');
  }
  return true;
}

function checkDeferred() {
  const p = path.join(ROOT, DEFERRED);
  if (!fs.existsSync(p)) return true;
  const text = fs.readFileSync(p, 'utf8');
  for (const s of [
    '不是计划', '不是进度', '不是第二路线图',
    '联网安装器', '完整安装包', '完整解压包',
    '原生', '默认安装路径', '三根', 'UDF', '版本',
    '快捷方式', '自启', '公开', 'Apache-2.0', '第三方', '用户环境', '延期'
  ]) {
    if (!text.includes(s)) errors.push(`deferred design missing "${s}"`);
  }
  return true;
}

function checkEvidenceIndex() {
  const p = path.join(ROOT, 'docs/evidence/README.md');
  if (!fs.existsSync(p)) return;
  const text = fs.readFileSync(p, 'utf8');
  if (!text.includes('2026-11-27-doc-realignment')) {
    errors.push('docs/evidence/README.md missing 2026-11-27-doc-realignment row');
  }
}

const linkCount = checkLinks();
checkPlaceholders();
const tables = checkSingleTable();
const adr = checkADR();
const deferred = checkDeferred();
checkEvidenceIndex();

if (errors.length) {
  console.error('DOC_CHECK_FAILED');
  for (const e of errors) console.error(' - ' + e);
  if (warnings.length) for (const w of warnings) console.error(' ! ' + w);
  process.exit(1);
}

console.log(`DOC_CHECK_OK links=${linkCount} adr=${adr ? 1 : 0} deferred=${deferred ? 1 : 0} table=${tables[0] ? tables[0].file : 'optional'} tableCount=${tables.length}`);
