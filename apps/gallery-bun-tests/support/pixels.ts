import type { Screenshot } from "../generated";

/** Read an integer rectangle in physical pixels from a captured frame, in RGBA order. */
export function pixels(frame: Screenshot, x: number, y: number, width: number, height = 1): Uint8Array {
  if (![x, y, width, height].every(Number.isSafeInteger) || x < 0 || y < 0 ||
      width <= 0 || height <= 0 || x + width > frame.width || y + height > frame.height) {
    throw new RangeError(`Invalid pixel region (${x}, ${y}, ${width}, ${height}) for ${frame.width}×${frame.height}`);
  }
  const offset = (y * frame.width + x) * 4;
  const bytes = width * 4;
  if (height === 1) return frame.rgba.subarray(offset, offset + bytes);
  const result = new Uint8Array(bytes * height);
  for (let row = 0; row < height; row++) {
    const start = offset + row * frame.width * 4;
    result.set(frame.rgba.subarray(start, start + bytes), row * bytes);
  }
  return result;
}
