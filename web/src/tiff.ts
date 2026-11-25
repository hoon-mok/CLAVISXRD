// SPDX-License-Identifier: Apache-2.0
// A small grey preview of a detector image (uncompressed TIFF, as src/io/tiff.rs reads). The engine
// reads the pixels that are integrated; this only draws them.

export interface TiffPreview {
  width: number;
  height: number;
  /** Grey values 0 to 255, rows from the first of the file. */
  grey: Uint8Array;
}

const BYTES: Record<number, number> = { 1: 1, 3: 2, 4: 4 };

/** Null when the file is of a kind this reader does not draw. */
export function tiffPreview(data: Uint8Array, size = 512): TiffPreview | null {
  try {
    return read(data, size);
  } catch {
    return null;
  }
}

function read(data: Uint8Array, size: number): TiffPreview | null {
  const v = new DataView(data.buffer, data.byteOffset, data.byteLength);
  const le = v.getUint8(0) === 0x49;
  const u16 = (at: number) => v.getUint16(at, le);
  const u32 = (at: number) => v.getUint32(at, le);
  if (u16(2) !== 42) return null;
  const tags = new Map<number, number[]>();
  const dir = u32(4);
  for (let i = 0; i < u16(dir); i++) {
    const e = dir + 2 + 12 * i;
    const n = BYTES[u16(e + 2)];
    const count = u32(e + 4);
    if (!n || count > 1 << 20) continue;
    const at = n * count <= 4 ? e + 8 : u32(e + 8);
    tags.set(u16(e), Array.from({ length: count }, (_, k) => (n === 1 ? v.getUint8(at + k) : n === 2 ? u16(at + 2 * k) : u32(at + 4 * k))));
  }
  const one = (tag: number, fallback: number) => tags.get(tag)?.[0] ?? fallback;
  const w = one(256, 0);
  const h = one(257, 0);
  const bits = one(258, 8);
  const format = one(339, 1);
  if (!w || !h || one(259, 1) !== 1 || one(277, 1) !== 1) return null;
  const bytes = bits / 8;
  const pixel: ((at: number) => number) | null =
    bits === 8 ? (at) => v.getUint8(at)
    : bits === 16 ? u16
    : bits === 32 && format === 3 ? (at) => v.getFloat32(at, le)
    : bits === 32 && format === 2 ? (at) => v.getInt32(at, le)
    : bits === 32 ? u32
    : null;
  if (!pixel) return null;
  const tw = one(322, 0);
  const th = one(323, 0);
  const rows = one(278, h);
  const offsets = tags.get(tw ? 324 : 273);
  if (!offsets) return null;
  const offset = (x: number, y: number) =>
    tw ? offsets[Math.floor(y / th) * Math.ceil(w / tw) + Math.floor(x / tw)] + ((y % th) * tw + (x % tw)) * bytes : offsets[Math.floor(y / rows)] + ((y % rows) * w + x) * bytes;

  // Blocks keep their largest pixel, so that thin rings stay visible.
  const step = Math.max(1, Math.ceil(Math.max(w, h) / size));
  const pw = Math.floor(w / step);
  const ph = Math.floor(h / step);
  const peak = new Float64Array(pw * ph);
  for (let y = 0; y < ph * step; y++)
    for (let x = 0; x < pw * step; x++) {
      const k = Math.floor(y / step) * pw + Math.floor(x / step);
      const p = pixel(offset(x, y));
      if (p > peak[k]) peak[k] = p;
    }
  const sorted = Float64Array.from(peak).sort();
  const lo = Math.log1p(sorted[Math.floor(0.02 * (sorted.length - 1))]);
  const hi = Math.log1p(sorted[Math.floor(0.998 * (sorted.length - 1))]);
  const grey = new Uint8Array(pw * ph);
  for (let k = 0; k < grey.length; k++) grey[k] = Math.max(0, Math.min(255, ((Math.log1p(peak[k]) - lo) / (hi - lo || 1)) * 255));
  return { width: pw, height: ph, grey };
}
