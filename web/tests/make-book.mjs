import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { deflateSync } from "node:zlib";

const table = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});
const crc32 = (bytes) => {
  let c = 0xffffffff;
  for (const byte of bytes) c = table[(c ^ byte) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
};

function chunk(type, data) {
  const out = Buffer.alloc(12 + data.length);
  out.writeUInt32BE(data.length, 0);
  out.write(type, 4, "ascii");
  data.copy(out, 8);
  out.writeUInt32BE(crc32(out.subarray(4, 8 + data.length)), 8 + data.length);
  return out;
}

function grayPng(width, height, seed) {
  const rows = Buffer.alloc((width + 1) * height);
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      const panel = x % 700 < 12 || y % 760 < 12;
      const tone = (x + y * 3 + seed) % 9 < 2 && ((x >> 5) + (y >> 5) + seed) % 3 === 0;
      const line = Math.abs(((x * 7 + y * 5 + seed * 13) % 401) - 200) < 2;
      rows[y * (width + 1) + 1 + x] = panel || line ? 20 : tone ? 90 : 238;
    }
  }
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header[8] = 8;
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(rows)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

const folder = process.argv[2];
mkdirSync(folder, { recursive: true });
const pages = [[1500, 2250], [1500, 2250], [3000, 2250], [1500, 2250], [1500, 2250]];
pages.forEach(([width, height], index) => {
  writeFileSync(join(folder, `p${String(index + 1).padStart(3, "0")}.png`), grayPng(width, height, index));
});
