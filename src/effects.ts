import type { EffectInfo, Layout, LayoutKey, Rgb } from "./api";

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
 * How each firmware effect is previewed on the board, keyed by `EffectInfo.animation`.
 * The firmware names and colour flags come from the vendor driver; the motion here is Keylume's approximation for the screen.
 */
export const PLANS: Record<string, EffectPlan> = {
  fixed: { anim: "steady" },
  breathe: { anim: "breathe" },
  rainbow: { anim: "hue", hue: (g) => g.nx },
  flash: { anim: "flash" },
  drops: { anim: "twinkle", delay: (g) => g.rand, peak: (g) => 0.55 + 0.45 * g.rand },
  wheel: { anim: "hue", hue: (g) => g.angle },
  ripples: { anim: "wave", delay: (g) => g.r },
  stars: {
    anim: "twinkle",
    delay: (g) => g.rand,
    peak: (g) => 0.35 + 0.65 * frac(g.rand * 7.3),
  },
  shadow: { anim: "sweep", delay: (g) => g.nx },
  snake: { anim: "sweep", delay: snakePhase },
  stream: {
    anim: "stream",
    hue: (g) => g.nx * 0.45 + g.ny * 0.55,
    delay: (g) => (g.nx + g.ny) / 2,
  },
  reaction: { anim: "wave", delay: (g) => frac(g.rand * 3.1) },
  sine: { anim: "wave", delay: (g) => g.nx },
  scan: { anim: "sweep", delay: (g) => g.nx },
  windmill: { anim: "hue", hue: (g) => Math.floor(g.angle * 6 + 0.0001) / 6 },
  waterfall: { anim: "hue", hue: (g) => g.ny },
  blossom: { anim: "hue", hue: (g) => g.r },
  storm: {
    anim: "stream",
    hue: (g) => g.angle + g.r * 0.5,
    delay: (g) => g.nx,
  },
  collision: {
    anim: "stream",
    hue: (g) => Math.abs(g.nx - 0.5) * 1.1,
    delay: (g) => Math.abs(g.nx - 0.5) + g.ny * 0.25,
  },
  perfect: { anim: "wave", delay: (g) => 1 - g.ny },
};

/** Vendor drawings have uneven empty margins; the preview uses only the area the keys cover. */
export function trimLayout(layout: Layout): Layout {
  if (layout.keys.length === 0) return layout;
  const left = Math.min(...layout.keys.map((key) => key.x));
  const top = Math.min(...layout.keys.map((key) => key.y));
  return {
    ...layout,
    width: Math.max(...layout.keys.map((key) => key.x + key.w)) - left,
    height: Math.max(...layout.keys.map((key) => key.y + key.h)) - top,
    keys: layout.keys.map((key) => ({ ...key, x: key.x - left, y: key.y - top })),
  };
}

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

/** Light of keyboards whose LEDs have no colour control. */
export const WHITE_LIGHT: Rgb = { r: 238, g: 243, b: 255 };

/** What the preview needs to know about the selected effect. */
export interface EffectLight {
  plan: EffectPlan | undefined;
  /** Colour of the whole board, or null when the effect cycles through colours itself. */
  color: Rgb | null;
}

/** A keyboard is monochrome when none of its effects accept or cycle colours. */
export function lightFor(effect: EffectInfo | null, color: Rgb, monochrome: boolean): EffectLight {
  const plan = effect ? PLANS[effect.animation] ?? PLANS.fixed : undefined;
  if (monochrome) return { plan, color: WHITE_LIGHT };
  return { plan, color: effect?.color === false ? null : color };
}

/** Colour-cycling plans shown in one colour keep their direction as a moving wave of brightness. */
export function motionOf({ plan, color }: EffectLight): Pick<EffectPlan, "anim" | "delay"> {
  if (!plan) return { anim: "steady" };
  if (color && plan.anim === "hue") return { anim: "wave", delay: plan.hue };
  return { anim: plan.anim, delay: plan.delay };
}

/** Hue for multicolour effects; plans without their own hue spread the rainbow across the board. */
function hueAt(plan: EffectPlan | undefined, g: KeyGeom): number {
  const value = plan?.hue ? plan.hue(g) : g.nx;
  return Math.round(frac(value) * 360);
}

export function lookFor(light: EffectLight, g: KeyGeom, duration: number): KeyLook {
  const { plan, color } = light;
  const delay = motionOf(light).delay;
  const lit = color ? hslString(color) : `hsl(${hueAt(plan, g)} 86% 60%)`;
  const phase = delay ? clamp01(delay(g)) : 0;
  const peak = plan?.peak ? Math.min(1, Math.max(0.2, plan.peak(g))) : 1;
  return { lit, delay: `${(-phase * duration).toFixed(2)}s`, peak };
}

/** Frozen frame of an effect: brightness of a key 0..1, used by the small effect pictures. */
function frozenLevel(light: EffectLight, g: KeyGeom): number {
  const peak = light.plan?.peak ? light.plan.peak(g) : 1;
  const delay = motionOf(light).delay;
  if (!delay) return peak;
  const wave = 0.5 + 0.5 * Math.cos(delay(g) * Math.PI * 2);
  return (0.14 + 0.86 * wave * wave) * peak;
}

export interface ThumbCell {
  id: string;
  lit: string;
  level: number;
}

const THUMB_COLUMNS = 10;
const THUMB_ROWS = 3;

/** Cells of a 10 × 3 miniature board showing one frame of the effect. */
export function thumbCells(light: EffectLight): ThumbCell[] {
  const board: Layout = { device: "thumb", width: THUMB_COLUMNS, height: THUMB_ROWS, keys: [] };
  return Array.from({ length: THUMB_COLUMNS * THUMB_ROWS }, (_, index) => {
    const x = index % THUMB_COLUMNS;
    const y = Math.floor(index / THUMB_COLUMNS);
    const geom = keyGeom({ id: `T${index + 1}`, label: "", x, y, w: 1, h: 1 }, board);
    return { id: `T${index}`, lit: lookFor(light, geom, 1).lit, level: frozenLevel(light, geom) };
  });
}

/** Light the board throws on the desk: colours sampled from left to right. */
export function deskLight(light: EffectLight): string {
  if (light.color) return hslString(light.color);
  const stops = [0.05, 0.25, 0.5, 0.75, 0.95].map((nx) => {
    const hue = hueAt(light.plan, { nx, ny: 0.8, r: Math.abs(nx - 0.5) * 2, angle: nx / 2, rand: 0.5 });
    return `hsl(${hue} 80% 58%) ${Math.round(nx * 100)}%`;
  });
  return `linear-gradient(90deg, ${stops.join(", ")})`;
}
