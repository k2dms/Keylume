import { invoke } from "@tauri-apps/api/core";

export interface Rgb {
  r: number;
  g: number;
  b: number;
}

/** What the user can change. `mode === 0` means the backlight is off. */
export interface Lighting {
  mode: number;
  brightness: number;
  speed: number;
  color: Rgb;
}

export interface DeviceSnapshot {
  mode: number;
  brightness: number | null;
  speed: number | null;
  game: boolean;
  color?: Rgb | null;
}

export interface ApplyResult {
  state: DeviceSnapshot;
  verified: boolean;
}

export type SupportTier = "verified" | "experimental" | "cataloged";

export interface DetectedDevice {
  key: string;
  vid: number;
  pid: number;
  product: string;
  family: string;
  displayName: string;
  layoutId: string;
  verifiedProfile: string;
  support: SupportTier;
  needsLayoutChoice: boolean;
  layoutChoices: string[];
  protocolFamily: string;
  writable: boolean;
  catalogId?: string | null;
  model?: string | null;
  /** Effects this keyboard supports when narrower than the protocol list. */
  effectIds?: number[];
}

export interface EffectInfo {
  id: number;
  name: string;
  original: string;
  speed: boolean;
  brightness: boolean;
  color: boolean;
  animation: string;
}

export interface CatalogDevice {
  id: string;
  brand: string;
  model: string;
  support: SupportTier;
  protocol: string;
  keys: number;
  note: string;
  vid?: number;
  pid?: number;
  layoutId?: string;
}

export interface LayoutKey {
  id: string;
  label: string;
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Layout {
  device: string;
  width: number;
  height: number;
  keys: LayoutKey[];
}

export interface ProtocolCapabilities {
  effects: EffectInfo[];
  /** Effects of layouts whose firmware numbers them differently. */
  layoutEffects?: Record<string, EffectInfo[]>;
  fixedLayout: boolean;
  restoresColor: boolean;
}

export interface CatalogSnapshot {
  devices: CatalogDevice[];
  effects: EffectInfo[];
  protocols?: Record<string, ProtocolCapabilities>;
  layouts: Record<string, Layout>;
}

export interface Profiles {
  slots: (Lighting | null)[];
}

export const EMPTY_PROFILES: Profiles = { slots: [null, null, null] };

export const OFF_MODE = 0;

/** Vendor default base colour, written by the "restore original" action. */
export const VENDOR_RED: Rgb = { r: 255, g: 0, b: 0 };

/** Starting point before the keyboard reports anything. */
export const DEFAULT_COLOR: Rgb = { r: 255, g: 176, b: 58 };
export const DEFAULT_LIGHTING: Lighting = {
  mode: 11,
  brightness: 3,
  speed: 3,
  color: DEFAULT_COLOR,
};

export interface ColorPreset {
  name: string;
  hex: string;
}

/** The seven colours of the official K500-B94 app, plus the Keylume default. */
export const COLOR_PRESETS: ColorPreset[] = [
  { name: "Красный", hex: "#FF0000" },
  { name: "Жёлтый", hex: "#FFFF00" },
  { name: "Зелёный", hex: "#00FF00" },
  { name: "Голубой", hex: "#00FFFF" },
  { name: "Синий", hex: "#0000FF" },
  { name: "Пурпурный", hex: "#FF00FF" },
  { name: "Белый", hex: "#FFFFFF" },
  { name: "Янтарный", hex: "#FFB03A" },
];

export const MAX_BRIGHTNESS = 4;

export function clampBrightness(value: number): number {
  return Math.min(MAX_BRIGHTNESS, Math.max(0, Math.round(value)));
}

export function clampSpeed(value: number): number {
  return Math.min(4, Math.max(1, Math.round(value)));
}

export function rgbToHex({ r, g, b }: Rgb): string {
  const part = (v: number) => v.toString(16).padStart(2, "0").toUpperCase();
  return `#${part(r)}${part(g)}${part(b)}`;
}

export function hexToRgb(hex: string): Rgb | null {
  const text = hex.trim().replace(/^#/, "");
  if (!/^[0-9a-fA-F]{6}$/.test(text)) return null;
  return {
    r: Number.parseInt(text.slice(0, 2), 16),
    g: Number.parseInt(text.slice(2, 4), 16),
    b: Number.parseInt(text.slice(4, 6), 16),
  };
}

export function sameLighting(a: Lighting, b: Lighting): boolean {
  return (
    a.mode === b.mode &&
    a.brightness === b.brightness &&
    a.speed === b.speed &&
    a.color.r === b.color.r &&
    a.color.g === b.color.g &&
    a.color.b === b.color.b
  );
}

export function protocolFor(
  catalog: CatalogSnapshot | null,
  device: DetectedDevice | null,
): ProtocolCapabilities | null {
  if (!catalog || !device) return null;
  return catalog.protocols?.[device.protocolFamily] ?? null;
}

/** Effects the selected keyboard can show with the chosen layout. */
export function effectsFor(
  catalog: CatalogSnapshot | null,
  device: DetectedDevice | null,
  layoutId: string | null,
): EffectInfo[] {
  const protocol = protocolFor(catalog, device);
  const base = (layoutId && protocol?.layoutEffects?.[layoutId]) || protocol?.effects || catalog?.effects || [];
  const ids = device?.effectIds;
  return ids ? base.filter((effect) => ids.includes(effect.id)) : base;
}

/** Closest supported effect: the preferred one, then the default, then the first in the list. */
export function supportedMode(effects: EffectInfo[], preferred: number): number {
  const has = (id: number) => effects.some((effect) => effect.id === id);
  if (has(preferred)) return preferred;
  if (has(DEFAULT_LIGHTING.mode)) return DEFAULT_LIGHTING.mode;
  return effects[0]?.id ?? DEFAULT_LIGHTING.mode;
}

/** Turns a device state read into a draft, keeping the local colour when the keyboard reports none. */
export function lightingFromSnapshot(
  snapshot: DeviceSnapshot,
  local: Lighting,
  effects: EffectInfo[],
): Lighting {
  const color = snapshot.color ?? local.color;
  const mode = supportedMode(effects, local.mode);
  const brightness = clampBrightness(snapshot.brightness ?? local.brightness);
  const speed = clampSpeed(snapshot.speed ?? local.speed);
  if (snapshot.mode === OFF_MODE || effects.some((effect) => effect.id === snapshot.mode)) {
    return { mode: snapshot.mode, brightness, speed, color };
  }
  // Game mode (vendor mode 21) is not an effect: offer the last lit effect instead.
  return { ...local, mode, color };
}

export function deviceUsbId(device: DetectedDevice): string {
  const hex = (v: number) => v.toString(16).padStart(4, "0");
  return `${hex(device.vid)}:${hex(device.pid)}`;
}

export const api = {
  catalog: () => invoke<CatalogSnapshot>("get_catalog"),
  scan: () => invoke<DetectedDevice[]>("scan_devices"),
  readState: (key: string) => invoke<DeviceSnapshot>("read_state", { key }),
  apply: (key: string, lighting: Lighting, layoutId?: string) =>
    invoke<ApplyResult>(
      "apply_lighting",
      layoutId ? { key, lighting, layoutId } : { key, lighting },
    ),
  restore: (key: string) => invoke<ApplyResult>("restore_original", { key }),
  selectLayout: (key: string, layoutId: string) => invoke<string>("select_layout", { key, layoutId }),
  loadProfiles: () => invoke<Profiles>("load_profiles"),
  saveProfile: (slot: number, lighting: Lighting | null) =>
    invoke<Profiles>("save_profile", { slot, lighting }),
};
