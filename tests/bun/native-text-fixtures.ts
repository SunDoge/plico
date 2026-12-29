// Logical coordinates, integer physical baselines for the controlled samples.
export type Row = {
  text: string;
  x: number;
  size: number;
  weight: number;
  width?: number;
  lineHeight?: number;
  color?: string;
  alpha?: number;
  ellipsis?: boolean;
} & ({ top: number; baseline?: never } | { baseline: number; top?: never });

export interface Fixture {
  name: string;
  scales: number[];
  fontFamily: string;
  background: string;
  foreground: string;
  width: number;
  height: number;
  rows: Row[];
  measureOnly?: boolean;
}

const styles = [[13, 400], [15, 500], [20, 700]] as const;
const scales = [1, 1.25, 1.5, 1.75, 2];
const fontFamily = "Noto Sans, Noto Sans CJK SC, sans-serif";

function controlled(glyphs: boolean) {
  const rows: Row[] = [];
  let line = 0;
  for (const [size, weight] of styles) {
    if (!glyphs) {
      for (const text of [
        "Plicowarden   Accounts   Search", "alex.morgan@example.com  0123456789",
        "个人密码库与所有登录项目", "用户名和密码保护账户安全", "个人密码库   搜索所有登录项目",
      ]) {
        rows.push({ text, x: 20, size, weight, baseline: 28 + 36 * line++ });
      }
      continue;
    }
    // Separate glyphs, so differing advances cannot affect raster comparisons.
    for (const phase of [0, 0.25, 0.5, 0.75]) {
      for (const sample of ["lHmiosaeAQ386W", "登用密账码名置我中文小圆角字"]) {
        const baseline = 28 + 36 * line++;
        for (const [i, text] of [...sample].entries()) {
          rows.push({ text, x: 20 + 32 * i + phase, size, weight, baseline });
        }
      }
    }
  }
  return { width: 480, height: line * 36, rows };
}

// Desktop palette and vault-like row metrics. No application or vault data.
function tones(foreground: string, muted: string, accent: string) {
  const rows: Row[] = [];
  let line = 0;
  for (const size of [11, 12, 13, 14, 15, 16, 20, 24]) {
    for (const color of [{ color: foreground }, { color: muted }, { color: foreground, alpha: 138 }, { color: accent }]) {
      const baseline = 24 + 32 * line++;
      for (const [column, weight] of [400, 500, 700].entries()) {
        rows.push({ text: "Vault 09 登录", x: 16 + 192 * column, size, weight, baseline, ...color });
      }
    }
  }
  return { width: 576, height: line * 32, rows };
}

function list(muted: string) {
  const rows: Row[] = [
    { x: 20, top: 12, text: "个人密码库   Personal vault", size: 20, weight: 700, lineHeight: 28 },
  ];
  let top = 56;
  for (const [title, subtitle] of [
    ["Account settings", "alex.morgan@example.com"],
    ["个人账户与安全设置", "最近使用于 2026 年 12 月 29 日"],
    ["Office · 财务报表", "two-factor sign-in   0123456789"],
    ["Archive 2026 — notifications and billing settings", "work.account.for.notifications@example.com"],
    ["工作区账户与登录密码的管理及历史记录", "这是一条用于检查中英文过长文本截断的说明"],
    ["Résumé · fi fl ffi AV To", "Équipe · Café · naïve · 3.14159"],
  ]) {
    const box = { x: 20, width: 260, ellipsis: true };
    rows.push({ ...box, top, text: title, size: 15, weight: 500, lineHeight: 21 });
    rows.push({ ...box, top: top + 23, text: subtitle, size: 13, weight: 400, lineHeight: 17, color: muted });
    top += 56;
  }
  return { width: 308, height: top, rows };
}

const paragraphs = [
  "The quick brown fox jumps over the lazy dog. Account settings and billing history.",
  "个人密码库里的登录项目、支付卡和安全笔记，均可通过搜索快速找到。",
  "从 Firefox 导入 28 个账户，保存到 Personal Vault 后可在其他设备上同步。",
  "https://example.com/account/preferences?language=zh-CN&tab=history",
];

function wrapping() {
  const rows: Row[] = [];
  let top = 16;
  for (const text of paragraphs) {
    let x = 16;
    for (const width of [160, 224, 288]) {
      rows.push({ text, size: 14, weight: 400, x, top, width, lineHeight: 21 });
      x += width + 20;
    }
    top += 128;
  }
  return { width: 744, height: top, rows };
}

function widthSweep() {
  const rows: Row[] = [];
  for (const text of [
    ...paragraphs, "从 Office 365 登录邮箱，会收到来自 account@example.com 的验证邮件。", "看板 · Design / Archive #1586",
  ]) {
    for (let width = 124; width <= 404; width += 4) {
      rows.push({ text, top: 0, x: 0, size: 14, weight: 400, width, lineHeight: 21 });
    }
  }
  return { width: 456, height: 208, rows, measureOnly: true };
}

// Keep the glyph origins identical at each density. Static fonts can map
// multiple requested weights to exactly the same face.
function weights() {
  const steps = [350, 400, 450, 500, 525, 550, 575, 600, 625, 649, 650, 651, 675, 700, 750, 800];
  const rows = steps.flatMap((weight, i) =>
    ["Office 09 · Account", "个人账户与安全设置"].map((text, j) => ({
      text, x: 16 + 190 * j, size: 15, weight, baseline: 24 + 32 * i,
    })),
  );
  return { width: 392, height: steps.length * 32, rows };
}

export function* fixtures(): Generator<Fixture> {
  for (const dark of [false, true]) {
    const suffix = dark ? "-dark" : "-light";
    const mono = { scales, fontFamily, background: dark ? "#000000" : "#ffffff", foreground: dark ? "#ffffff" : "#000000" };
    yield { name: "lines" + suffix, ...mono, ...controlled(false) };
    yield { name: "glyphs" + suffix, ...mono, ...controlled(true) };
    const muted = dark ? "#a9a9b2" : "#68686f";
    const theme = { scales, fontFamily, background: dark ? "#333335" : "#ffffff", foreground: dark ? "#f4f4f6" : "#1d1d20" };
    yield { name: "tones" + suffix, ...theme, ...tones(theme.foreground, muted, dark ? "#80b1ff" : "#0868d7") };
    yield { name: "list" + suffix, ...theme, ...list(muted) };
  }
  const paper = { scales, fontFamily, background: "#ffffff", foreground: "#1d1d20" };
  yield { name: "weights", ...paper, ...weights() };
  yield { name: "wrapping", ...paper, ...wrapping() };
  yield {
    name: "long", ...paper, width: 440, height: 1040,
    rows: [{
      top: 24, x: 14, size: 15, weight: 500, lineHeight: 21, width: 412,
      text: Array(45).fill("从 Office 365 登录邮箱 会收到来自账户的验证邮件").join("\n"),
    }],
  };
  yield { name: "sweep", ...paper, ...widthSweep() };
}
