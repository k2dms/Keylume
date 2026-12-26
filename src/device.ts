import { protocolFor, type CatalogDevice, type CatalogSnapshot, type DetectedDevice, type SupportTier } from "./api";

const USB_ID = /\b[0-9a-f]{4}:[0-9a-f]{4}\b/i;
const HID_JARGON = /0x[0-9a-f]+|hid#|\\\\[?]\\hid|usage[_\s-]?page/i;

export function looksTechnical(text: string): boolean {
  return USB_ID.test(text) || HID_JARGON.test(text);
}

/** Scan payload from the current backend. Extra keys from older builds are ignored. */
export type DetectedDeviceView = DetectedDevice & {
  support?: SupportTier;
  catalogId?: string | null;
  model?: string | null;
  needsLayoutChoice?: boolean;
  layoutChoices?: string[];
  writable?: boolean;
};

export type CatalogDeviceView = CatalogDevice & {
  vid?: number;
  pid?: number;
  layoutId?: string;
};

export type CatalogSnapshotView = CatalogSnapshot & {
  layouts?: Record<string, CatalogSnapshot["layouts"][string]>;
};

export function catalogLayouts(catalog: CatalogSnapshot | null): Record<string, CatalogSnapshot["layouts"][string]> {
  return catalog?.layouts ?? {};
}

export function layoutKeys(catalog: CatalogSnapshot | null): string[] {
  return Object.keys(catalogLayouts(catalog));
}

export function findCatalogMatch(
  catalog: CatalogSnapshot | null,
  device: DetectedDeviceView,
): CatalogDeviceView | null {
  if (!catalog) return null;
  const devices = catalog.devices as CatalogDeviceView[];
  if (device.catalogId) {
    const byId = devices.find((item) => item.id === device.catalogId);
    if (byId) return byId;
  }
  if (device.needsLayoutChoice) return null;
  if (device.model) {
    const byModel = devices.find((item) => item.model === device.model);
    if (byModel) return byModel;
  }
  const byProfile = devices.find(
    (item) => item.model === device.verifiedProfile || item.id === device.verifiedProfile,
  );
  if (byProfile) return byProfile;
  const byLayout = devices.find((item) => item.id === device.layoutId || item.layoutId === device.layoutId);
  return byLayout ?? null;
}

export function supportOf(device: DetectedDeviceView, catalog: CatalogSnapshot | null): SupportTier {
  if (device.support === "verified" || device.support === "experimental" || device.support === "cataloged") {
    return device.support;
  }
  const match = findCatalogMatch(catalog, device);
  if (match?.support === "verified" || match?.support === "experimental" || match?.support === "cataloged") {
    return match.support;
  }
  // A device the current scan already opened is at least the same family.
  return "experimental";
}

export function supportLabel(tier: SupportTier): string {
  if (tier === "verified") return "Проверено";
  if (tier === "cataloged") return "Только в списке";
  return "Пробная поддержка";
}

export function layoutLabel(catalog: CatalogSnapshot | null, id: string): string {
  const match = catalog?.devices.find((item) => item.layoutId === id);
  if (match?.model && !looksTechnical(match.model)) return match.model;
  const layout = catalog?.layouts[id];
  if (layout?.device && !looksTechnical(layout.device)) return layout.device;
  return id;
}

export function userFacingDeviceName(
  device: DetectedDeviceView,
  catalog: CatalogSnapshot | null,
  chosenLayoutId?: string | null,
): string {
  const match = findCatalogMatch(catalog, device);
  if (match) {
    const label = `${match.brand} ${match.model}`.trim();
    if (label && !looksTechnical(label)) return label;
    if (match.brand && !looksTechnical(match.brand)) return `Клавиатура ${match.brand}`;
  }
  if (chosenLayoutId) {
    const byLayout = catalog?.devices.find((item) => item.layoutId === chosenLayoutId);
    if (byLayout) {
      const label = `${byLayout.brand} ${byLayout.model}`.trim();
      if (label && !looksTechnical(label)) return label;
    }
  }
  const candidates = [device.model, device.displayName, device.product, device.verifiedProfile];
  for (const value of candidates) {
    const text = value?.trim();
    if (text && !looksTechnical(text)) return text;
  }
  return "Клавиатура Machenike";
}

export function layoutChoicesFor(device: DetectedDeviceView, catalog: CatalogSnapshot | null): string[] {
  const keys = layoutKeys(catalog);
  if (Array.isArray(device.layoutChoices) && device.layoutChoices.length > 0) {
    const named = device.layoutChoices.filter((id) => keys.includes(id));
    if (named.length > 0) return named;
  }
  return keys;
}

export function hasFixedLayout(device: DetectedDeviceView | null, catalog: CatalogSnapshot | null): boolean {
  if (!device) return false;
  if (protocolFor(catalog, device as DetectedDevice)?.fixedLayout) return true;
  return Boolean(
    device.writable &&
      device.protocolFamily === "sinowealth-258a-0049" &&
      device.model &&
      device.catalogId &&
      device.layoutChoices?.length === 1,
  );
}

export function resolveLayoutId(
  device: DetectedDeviceView | null,
  catalog: CatalogSnapshot | null,
  chosen: string | null,
): string | null {
  if (!catalog || !device) return null;
  const layouts = catalogLayouts(catalog);
  const fixed = hasFixedLayout(device, catalog);
  if (
    chosen &&
    layouts[chosen] &&
    chosen !== "k500-b61" &&
    (!fixed || device.layoutChoices?.includes(chosen))
  ) return chosen;
  if (device.layoutId && layouts[device.layoutId]) return device.layoutId;
  const choices = layoutChoicesFor(device, catalog);
  if (choices.length === 1) return choices[0];
  return choices[0] ?? null;
}

export function needsLayoutPicker(device: DetectedDeviceView, catalog: CatalogSnapshot | null): boolean {
  if (device.needsLayoutChoice) return layoutChoicesFor(device, catalog).length > 0;
  return layoutChoicesFor(device, catalog).length > 1;
}

export function canControl(device: DetectedDeviceView, catalog: CatalogSnapshot | null): boolean {
  if (device.writable === false) return false;
  if (device.writable === true) return true;
  return supportOf(device, catalog) !== "cataloged";
}

export function plainError(error: unknown): string {
  const raw =
    typeof error === "string" ? error : error instanceof Error ? error.message : String(error);
  if (/invoke/i.test(raw) && /undefined|not a function|__TAURI__/i.test(raw)) {
    return "Нет связи с окном приложения. Запустите Keylume, а не страницу в браузере.";
  }
  if (
    looksTechnical(raw) ||
    /hidapi|HidApi|feature report|HID-интерфейс|\bHID\b|кадр(ом)? b[0-9a-f]|report\s*[56]/i.test(raw)
  ) {
    return "Связь с клавиатурой прервалась. Закройте другие программы подсветки и повторите поиск.";
  }
  return raw;
}

export function hexVidPid(vid?: number, pid?: number): string | null {
  if (vid == null || pid == null) return null;
  const hex = (value: number) => value.toString(16).padStart(4, "0");
  return `${hex(vid)}:${hex(pid)}`;
}
