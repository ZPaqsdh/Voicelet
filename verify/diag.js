const fs = require('fs');
const s = fs.readFileSync('D:/AAA/APP/Voicelet/prototype-html/RareUI组件选型预览.html', 'utf8');
console.log('static class="card" count:', (s.match(/class="card"/g) || []).length);
console.log('fd inner card spans:', (s.match(/<span class="card"><\/span>/g) || []).length);
console.log('err text present in src:', s.includes('演示初始化失败'));
// REST 真实条目数：数以 {n:' 开头且紧跟 en: 的
const items = [...s.matchAll(/\{n:'([^']+)',en:'([^']+)'/g)].map(m => m[1]);
console.log('REST real items:', items.length);
console.log(items.join(' | '));
