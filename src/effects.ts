import type { EffectInfo, Layout, LayoutKey, Lighting, Rgb } from "./api";

/** Position of a key on the board, normalised to 0..1, plus a stable pseudo-random value. */
export interface KeyGeom {
  nx: number;
  ny: number;
  r: number;
  angle: number;
  rand: number;
}

export type AnimName = "steady" | "breathe" | "flash" | "twinkle" | "wave" | "sweep" | "stream" | "hue";

export interface EffectPlan {
  anim: AnimName;
  /** 0..1 position along the board → hue = value * 360. Absent for effects that use the chosen colour. */
  hue?: (g: KeyGeom) => number;
  /** 0..1 phase offset inside one animation cycle. */
  delay?: (g: KeyGeom) => number;
  /** 0..1 opacity multiplier so some keys can sit dimmer. */
  peak?: (g: KeyGeom) => number;
  /** Chip colour for effects that ignore the chosen colour. */
  swatchHue?: number;
}

export interface KeyLook {
  lit: string;
  delay: string;
  peak: number;
}

const clamp01 = (x: number) => Math.min(1, Math.max(0, x));
const frac = (x: number) => x - Math.floor(x);

function snakePhase(g: KeyGeom): number {
  const row = Math.min(5, Math.floor(g.ny * 6));
  const col = row % 2 === 0 ? g.nx : 1 - g.nx;
  return clamp01((row + col) / 6);
}

/**
 * How each firmware effect is previewed on the board. The firmware names and colour flags
 * come from the vendor driver; the motion here is Keylume's approximation for the screen.
 */
export const PLANS: Record<number, EffectPlan> = {
  1: { anim: "steady" },
  2: { anim: "breathe" },
  3: { anim: "hue", hue: (g) => g.nx, swatchHue: 6 },
  4: { anim: "flash" },
  5: { anim: "twinkle", delay: (g) => g.rand, peak: (g) => 0.55 + 0.45 * g.rand },
  6: { anim: "hue", hue: (g) => g.angle, swatchHue: 48 },
  7: { anim: "wave", delay: (g) => g.r },
  8: {
    anim: "twinkle",
    delay: (g) => g.rand,
    peak: (g) => 0.35 + 0.65 * frac(g.rand * 7.3),
  },
  9: { anim: "sweep", delay: (g) => g.nx },
  10: { anim: "sweep", delay: snakePhase },
  11: {
    anim: "stream",
    hue: (g) => g.nx * 0.45 + g.ny * 0.55,
    delay: (g) => (g.nx + g.ny) / 2,
    swatchHue: 198,
  },
  12: { anim: "wave", delay: (g) => frac(g.rand * 3.1) },
  13: { anim: "wave", delay: (g) => g.nx },
  14: { anim: "sweep", delay: (g) => g.nx },
  15: { anim: "hue", hue: (g) => Math.floor(g.angle * 6 + 0.0001) / 6, swatchHue: 146 },
  16: { anim: "hue", hue: (g) => g.ny, swatchHue: 192 },
  17: { anim: "hue", hue: (g) => g.r, swatchHue: 320 },
  18: {
    anim: "stream",
    hue: (g) => g.angle + g.r * 0.5,
    delay: (g) => g.nx,
    swatchHue: 266,
  },
  19: {
    anim: "stream",
    hue: (g) => Math.abs(g.nx - 0.5) * 1.1,
    delay: (g) => Math.abs(g.nx - 0.5) + g.ny * 0.25,
    swatchHue: 22,
  },
  20: { anim: "wave", delay: (g) => 1 - g.ny },
};

export function keyGeom(key: LayoutKey, layout: Layout): KeyGeom {
  const cx = key.x + key.w / 2;
  const cy = key.y + key.h / 2;
  const nx = clamp01(cx / layout.width);
  const ny = clamp01(cy / layout.height);
  const dx = cx - layout.width / 2;
  const dy = cy - layout.height / 2;
  const angle = clamp01((Math.atan2(dy, dx) + Math.PI) / (Math.PI * 2));
  const r = clamp01(Math.hypot(dx / (layout.width / 2), dy / (layout.height / 2)) / Math.SQRT2);
  const seed = Number.parseInt(key.id.replace(/\D/g, ""), 10) || 1;
  const rand = frac(Math.sin(seed * 12.9898) * 43758.5453);
  return { nx, ny, r, angle, rand };
}

export function rgbToHsl({ r, g, b }: Rgb): { h: number; s: number; l: number } {
  const rn = r / 255;
  const gn = g / 255;
  const bn = b / 255;
  const max = Math.max(rn, gn, bn);
  const min = Math.min(rn, gn, bn);
  const delta = max - min;
  const l = (max + min) / 2;
  let h = 0;
  if (delta > 0) {
    if (max === rn) h = ((gn - bn) / delta) % 6;
    else if (max === gn) h = (bn - rn) / delta + 2;
    else h = (rn - gn) / delta + 4;
    h *= 60;
    if (h < 0) h += 360;
  }
  let s = 0;
  if (delta > 0) {
    s = delta / (1 - Math.abs(2 * l - 1));
  }
  return { h, s: s * 100, l: l * 100 };
}

export function hslString(rgb: Rgb): string {
  const { h, s, l } = rgbToHsl(rgb);
  return `hsl(${Math.round(h)} ${Math.round(s)}% ${Math.round(l)}%)`;
}

/** Overlay opacity per brightness step (0..4). */
export function alphaFor(brightness: number): number {
  return [0, 0.3, 0.48, 0.68, 0.88][Math.min(4, Math.max(0, brightness))];
}

/** Seconds for one animation cycle at speed 1..4. */
export function durationFor(speed: number): number {
  return [1.9, 1.5, 1.15, 0.8][Math.min(3, Math.max(0, speed - 1))];
}

export function lookFor(plan: EffectPlan | undefined, g: KeyGeom, color: Rgb, duration: number): KeyLook {
  const lit = plan?.hue ? `hsl(${Math.round(frac(((plan.hue(g) % 1) + 1) % 1) * 360)} 86% 60%)` : hslString(color);
  const phase = plan?.delay ? clamp01(plan.delay(g)) : 0;
  const peak = plan?.peak ? Math.min(1, Math.max(0.2, plan.peak(g))) : 1;
  return { lit, delay: `${(-phase * duration).toFixed(2)}s`, peak };
}

/** Colour of the glow around the keyboard preview. */
export function ambientFor(lighting: Lighting): string {
  const plan = PLANS[lighting.mode];
  if (!plan) return "var(--color-accent)";
  if (plan.hue) {
    const centre: KeyGeom = { nx: 0.5, ny: 0.5, r: 0, angle: 0.25, rand: 0.5 };
    return `hsl(${Math.round(frac(((plan.hue(centre) % 1) + 1) % 1) * 360)} 85% 58%)`;
  }
  return hslString(lighting.color);
}

/** Colour of the small keycap swatch on an effect button. */
export function swatchFor(effect: EffectInfo, color: Rgb): string {
  if (effect.color) return hslString(color);
  return `hsl(${PLANS[effect.id]?.swatchHue ?? 40} 82% 62%)`;
}
