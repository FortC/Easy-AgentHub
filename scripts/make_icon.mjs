// 生成 Easy-AgentHub 图标（1024x1024 PNG），供 `tauri icon` 派生全套平台图标。
// 纯 Node 实现（zlib + 手写 PNG 编码），零第三方依赖。
// 视觉设计：深邃午夜蓝-青碧渐变圆角卡片 + 居中枢纽节点与四个卫星互联节点（象征多 Agent 能力统一中枢）。
import { deflateSync } from "node:zlib";
import { writeFileSync, mkdirSync } from "node:fs";
import { dirname } from "node:path";

const W = 1024;
const H = 1024;
const px = new Uint8Array(W * H * 4);

function blendPx(x, y, r, g, b, a) {
  if (x < 0 || y < 0 || x >= W || y >= H || a <= 0) return;
  const i = (y * W + x) * 4;
  const sa = a / 255;
  const da = px[i + 3] / 255;
  const outA = sa + da * (1 - sa);
  if (outA <= 0) return;
  px[i] = Math.round((r * sa + px[i] * da * (1 - sa)) / outA);
  px[i + 1] = Math.round((g * sa + px[i + 1] * da * (1 - sa)) / outA);
  px[i + 2] = Math.round((b * sa + px[i + 2] * da * (1 - sa)) / outA);
  px[i + 3] = Math.round(outA * 255);
}

function inRoundedRect(sx, sy, m, r) {
  const x0 = m, y0 = m, x1 = W - m, y1 = H - m;
  if (sx < x0 || sx > x1 || sy < y0 || sy > y1) return false;
  const cx = Math.max(x0 + r, Math.min(sx, x1 - r));
  const cy = Math.max(y0 + r, Math.min(sy, y1 - r));
  const dx = sx - cx, dy = sy - cy;
  return dx * dx + dy * dy <= r * r;
}

function distToSegment(px0, py0, x1, y1, x2, y2) {
  const dx = x2 - x1;
  const dy = y2 - y1;
  const len2 = dx * dx + dy * dy;
  let t = len2 === 0 ? 0 : ((px0 - x1) * dx + (py0 - y1) * dy) / len2;
  t = Math.max(0, Math.min(1, t));
  const projX = x1 + t * dx;
  const projY = y1 + t * dy;
  return Math.hypot(px0 - projX, py0 - projY);
}

const CX = 512;
const CY = 512;
const sats = [
  { x: 272, y: 292, r: 68, color: [56, 189, 248] },  // Cyan (MCP)
  { x: 752, y: 292, r: 68, color: [167, 139, 250] }, // Violet (Skills)
  { x: 272, y: 732, r: 68, color: [52, 211, 153] },  // Emerald (CLI)
  { x: 752, y: 732, r: 68, color: [251, 191, 36] },  // Amber (Rules)
];

for (let y = 0; y < H; y++) {
  for (let x = 0; x < W; x++) {
    let inside = 0;
    for (const [ox, oy] of [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]]) {
      if (inRoundedRect(x + ox, y + oy, 56, 224)) inside++;
    }
    if (inside === 0) continue;

    // 背景对角渐变（深靛蓝 -> 深海蓝青）
    const t = (x * 0.65 + y * 0.35) / W;
    const glow = Math.max(0, 1 - Math.hypot(x - CX, y - CY) / 560);
    const bgR = Math.round(18 + t * 24 + glow * 26);
    const bgG = Math.round(24 + t * 34 + glow * 32);
    const bgB = Math.round(52 + t * 62 + glow * 54);
    blendPx(x, y, bgR, bgG, bgB, inside === 4 ? 255 : inside * 64);

    // 外圈微弱轨道环
    const distC = Math.hypot(x - CX, y - CY);
    if (Math.abs(distC - 318) <= 6) {
      const ringAlpha = Math.max(0, 1 - Math.abs(distC - 318) / 6) * 55;
      blendPx(x, y, 148, 197, 255, ringAlpha);
    }

    // 连接线（中心到四个卫星节点）
    for (const s of sats) {
      const dLine = distToSegment(x, y, CX, CY, s.x, s.y);
      if (dLine <= 22) {
        const alpha = dLine <= 16 ? 210 : (22 - dLine) / 6 * 210;
        blendPx(x, y, 196, 224, 255, alpha);
      }
    }

    // 四个卫星节点（白色外圈 + 彩色核心）
    for (const s of sats) {
      const ds = Math.hypot(x - s.x, y - s.y);
      if (ds <= s.r + 14) {
        const aOuter = ds <= s.r + 10 ? 255 : Math.max(0, (s.r + 14 - ds) / 4 * 255);
        blendPx(x, y, 240, 246, 255, aOuter);
      }
      if (ds <= s.r - 8) {
        const aInner = ds <= s.r - 12 ? 255 : Math.max(0, (s.r - 8 - ds) / 4 * 255);
        blendPx(x, y, s.color[0], s.color[1], s.color[2], aInner);
      }
    }

    // 中心枢纽主圆（亮青白环 + 靛紫渐变核心）
    if (distC <= 148) {
      const a = distC <= 142 ? 255 : Math.max(0, (148 - distC) / 6 * 255);
      blendPx(x, y, 248, 250, 255, a);
    }
    if (distC <= 116) {
      const a = distC <= 110 ? 255 : Math.max(0, (116 - distC) / 6 * 255);
      const ct = (x - (CX - 116)) / 232;
      const cr = Math.round(79 + ct * 50);
      const cg = Math.round(112 + ct * 78);
      const cb = Math.round(248 - ct * 10);
      blendPx(x, y, cr, cg, cb, a);
    }
    // 中心菱形亮点
    const diamond = Math.abs(x - CX) + Math.abs(y - CY);
    if (diamond <= 46) {
      const a = diamond <= 40 ? 255 : Math.max(0, (46 - diamond) / 6 * 255);
      blendPx(x, y, 255, 255, 255, a);
    }
  }
}

function crc32(buf) {
  let table = crc32.table;
  if (!table) {
    table = crc32.table = new Int32Array(256);
    for (let n = 0; n < 256; n++) {
      let c = n;
      for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
      table[n] = c;
    }
  }
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) c = table[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length);
  const typeBuf = Buffer.from(type, "ascii");
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(Buffer.concat([typeBuf, data])));
  return Buffer.concat([len, typeBuf, data, crc]);
}

const ihdr = Buffer.alloc(13);
ihdr.writeUInt32BE(W, 0);
ihdr.writeUInt32BE(H, 4);
ihdr[8] = 8;
ihdr[9] = 6;
const raw = Buffer.alloc(H * (1 + W * 4));
for (let y = 0; y < H; y++) {
  raw[y * (1 + W * 4)] = 0;
  Buffer.from(px.buffer, y * W * 4, W * 4).copy(raw, y * (1 + W * 4) + 1);
}
const png = Buffer.concat([
  Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
  chunk("IHDR", ihdr),
  chunk("IDAT", deflateSync(raw, { level: 9 })),
  chunk("IEND", Buffer.alloc(0)),
]);

const out = new URL("../src-tauri/app-icon.png", import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1");
mkdirSync(dirname(out), { recursive: true });
writeFileSync(out, png);
console.log("icon written:", out);
