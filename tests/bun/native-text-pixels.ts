import type { Page } from "playwright";
import type { Fixture } from "./native-text-fixtures";

// Read the original PNG at 1:1. Canvas never draws text. Project the RGB delta
// onto the full-coverage delta for each swatch, including its declared opacity.
export async function pixels(page: Page, png: Buffer, test: Fixture, scale: number) {
  const swatches = test.name.startsWith("tones-");
  const colors = swatches ? test.rows.map(row => ({
    color: row.color ?? test.foreground, alpha: row.alpha ?? 255,
  })) : [{ color: test.foreground, alpha: 255 }];
  return page.evaluate(async ({ src, background, colors, columns, width, height }) => {
    const image = new Image();
    image.src = src;
    await image.decode();
    if (width !== image.width || height !== image.height) throw Error("Capture size mismatch");
    const canvas = document.createElement("canvas");
    canvas.width = width;
    canvas.height = height;
    const ctx = canvas.getContext("2d")!;
    ctx.drawImage(image, 0, 0);
    const { data } = ctx.getImageData(0, 0, width, height);
    const rgb = (hex: string) => [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16));
    const bg = rgb(background);
    const w = width / columns;
    const h = height * columns / colors.length;
    return colors.map(({ color, alpha }, i) => {
      const [r, g, b] = rgb(color).map((v, c) => (v - bg[c]) * alpha / 255);
      const denominator = r * r + g * g + b * b;
      const x0 = i % columns * w;
      const y0 = Math.floor(i / columns) * h;
      let ink = 0, squares = 0;
      for (let y = y0; y < y0 + h; y++) {
        for (let x = x0; x < x0 + w; x++) {
          const p = (y * width + x) * 4;
          if (data[p + 3] !== 255) throw Error("Unexpected transparent pixel");
          const a = ((data[p] - bg[0]) * r + (data[p + 1] - bg[1]) * g + (data[p + 2] - bg[2]) * b) / denominator;
          ink += a;
          squares += a * a;
        }
      }
      if (!(ink > 0)) throw Error("Empty swatch " + i);
      return { ink, concentration: squares / ink };
    });
  }, {
    src: "data:image/png;base64," + png.toString("base64"), colors, columns: swatches ? 3 : 1,
    width: test.width * scale, height: test.height * scale, background: test.background,
  });
}
