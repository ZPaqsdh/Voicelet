const fs = require('fs');
const path = require('path');

const sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256];
const images = sizes.map((s) => ({
  size: s,
  data: fs.readFileSync(path.join(__dirname, 'png', `voicelet-${s}.png`)),
}));

const header = Buffer.alloc(6);
header.writeUInt16LE(0, 0); // reserved
header.writeUInt16LE(1, 2); // type: icon
header.writeUInt16LE(images.length, 4);

let offset = 6 + 16 * images.length;
const entries = [];
for (const img of images) {
  const e = Buffer.alloc(16);
  e.writeUInt8(img.size === 256 ? 0 : img.size, 0);
  e.writeUInt8(img.size === 256 ? 0 : img.size, 1);
  e.writeUInt8(0, 2); // color count
  e.writeUInt8(0, 3); // reserved
  e.writeUInt16LE(1, 4); // planes
  e.writeUInt16LE(32, 6); // bit count
  e.writeUInt32LE(img.data.length, 8);
  e.writeUInt32LE(offset, 12);
  offset += img.data.length;
  entries.push(e);
}

const ico = Buffer.concat([header, ...entries, ...images.map((i) => i.data)]);
fs.writeFileSync(path.join(__dirname, 'voicelet.ico'), ico);
console.log(`voicelet.ico ${ico.length} bytes, ${images.length} sizes: ${sizes.join(',')}`);
