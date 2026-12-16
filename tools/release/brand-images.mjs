// Generates the NSIS installer images (header 150x57, sidebar 164x314) from the app icon:
// the white Peripheral Studio mark on the app's black background. No dependencies.
// Usage: node tools/release/brand-images.mjs
import { readFileSync, writeFileSync } from "node:fs";
import { inflateSync } from "node:zlib";

function decodePng(buf) {
  let p = 8, w, h, depth, ctype, idat = [];
  while (p < buf.length) {
    const len = buf.readUInt32BE(p), type = buf.toString("ascii", p + 4, p + 8), data = buf.subarray(p + 8, p + 8 + len);
    if (type === "IHDR") { w = data.readUInt32BE(0); h = data.readUInt32BE(4); depth = data[8]; ctype = data[9]; if (data[12]) throw new Error("interlaced PNG"); }
    if (type === "IDAT") idat.push(data);
    p += 12 + len;
  }
  if (depth !== 8 || (ctype !== 6 && ctype !== 2)) throw new Error(`unsupported PNG ${depth}/${ctype}`);
  const bpp = ctype === 6 ? 4 : 3, raw = inflateSync(Buffer.concat(idat)), stride = w * bpp, out = Buffer.alloc(w * h * 4);
  let prev = Buffer.alloc(stride);
  for (let y = 0; y < h; y++) {
    const f = raw[y * (stride + 1)], line = Buffer.from(raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1)));
    for (let i = 0; i < stride; i++) {
      const a = i >= bpp ? line[i - bpp] : 0, b = prev[i], c = i >= bpp ? prev[i - bpp] : 0;
      const pa = Math.abs(b - c), pb = Math.abs(a - c), pc = Math.abs(a + b - 2 * c);
      line[i] = (line[i] + [0, a, b, (a + b) >> 1, pa <= pb && pa <= pc ? a : pb <= pc ? b : c][f]) & 255;
    }
    for (let x = 0; x < w; x++) for (let k = 0; k < 4; k++) out[(y * w + x) * 4 + k] = k < 3 ? line[x * bpp + k] : bpp === 4 ? line[x * bpp + 3] : 255;
    prev = line;
  }
  return { w, h, px: out };
}

// Area-averaged sample of the source over the destination pixel, composited on black.
function draw(dst, dw, src, ox, oy, size) {
  const s = src.w / size;
  for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) {
    let r = 0, g = 0, b = 0, n = 0;
    for (let sy = Math.floor(y * s); sy < Math.min(src.h, Math.floor((y + 1) * s)); sy++)
      for (let sx = Math.floor(x * s); sx < Math.min(src.w, Math.floor((x + 1) * s)); sx++) {
        const i = (sy * src.w + sx) * 4, a = src.px[i + 3] / 255;
        r += src.px[i] * a; g += src.px[i + 1] * a; b += src.px[i + 2] * a; n++;
      }
    const o = ((oy + y) * dw + ox + x) * 3;
    dst[o] = r / n; dst[o + 1] = g / n; dst[o + 2] = b / n;
  }
}

function bmp(w, h, rgb) {
  const row = Math.ceil((w * 3) / 4) * 4, size = 54 + row * h, b = Buffer.alloc(size);
  b.write("BM"); b.writeUInt32LE(size, 2); b.writeUInt32LE(54, 10); b.writeUInt32LE(40, 14);
  b.writeInt32LE(w, 18); b.writeInt32LE(h, 22); b.writeUInt16LE(1, 26); b.writeUInt16LE(24, 28); b.writeUInt32LE(row * h, 34);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const s = ((h - 1 - y) * w + x) * 3, o = 54 + y * row + x * 3;
    b[o] = rgb[s + 2]; b[o + 1] = rgb[s + 1]; b[o + 2] = rgb[s];
  }
  return b;
}

const icon = decodePng(readFileSync("app/src-tauri/icons/icon.png"));
const out = "app/src-tauri/installer/";
{ const w = 150, h = 57, px = new Uint8ClampedArray(w * h * 3); draw(px, w, icon, w - 49, 8, 41); writeFileSync(out + "header.bmp", bmp(w, h, px)); }
{ const w = 164, h = 314, px = new Uint8ClampedArray(w * h * 3); draw(px, w, icon, 34, 60, 96); writeFileSync(out + "sidebar.bmp", bmp(w, h, px)); }
console.log("wrote header.bmp and sidebar.bmp", icon.w, "x", icon.h);
