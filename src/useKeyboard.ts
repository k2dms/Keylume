import { useCallback, useEffect, useMemo, useState } from "react";
import {
  api,
  DEFAULT_LIGHTING,
  EMPTY_PROFILES,
  MAX_BRIGHTNESS,
  OFF_MODE,
  VENDOR_RED,
  effectsFor,
  lightingFromSnapshot,
  protocolFor,
  sameLighting,
  supportedMode,
  type CatalogSnapshot,
  type DetectedDevice,
  type DeviceSnapshot,
  type EffectInfo,
  type Lighting,
  type Profiles,
} from "./api";
import { canControl, plainError, resolveLayoutId } from "./device";

export type StatusKind = "ok" | "warn" | "error" | "info";

export interface Status {
  kind: StatusKind;
  text: string;
}

/** "unknown" when the keyboard does not report everything the draft contains. */
export type SyncState = "same" | "changed" | "unknown";

export type Task = "scan" | "read" | "apply" | "restore" | "profile" | null;

export function effectName(effects: EffectInfo[], mode: number): string {
  if (mode === OFF_MODE) return "Подсветка выключена";
  return effects.find((effect) => effect.id === mode)?.name ?? `Эффект ${mode}`;
}

function restoredText(monochrome: boolean, restoresColor: boolean): string {
  if (monochrome) return "Исходный режим возвращён.";
  if (restoresColor) return "Исходный режим и цвета клавиатуры возвращены.";
  return "Исходный режим возвращён. Базовый цвет сброшен на красный: клавиатура его не сообщает.";
}

/** Whether the keyboard reported every setting the effect uses, so the draft can be called a match. */
function fullyReported(state: DeviceSnapshot, effects: EffectInfo[], colorWritten: boolean): boolean {
  if (state.mode === OFF_MODE) return true;
  const effect = effects.find((item) => item.id === state.mode);
  if (!effect) return false;
  return (
    (!effect.brightness || state.brightness !== null) &&
    (!effect.speed || state.speed !== null) &&
    (!effect.color || Boolean(state.color) || colorWritten)
  );
}

/** Connection, draft lighting and every action that talks to the keyboard. */
export function useKeyboard() {
  const [catalog, setCatalog] = useState<CatalogSnapshot | null>(null);
  const [catalogError, setCatalogError] = useState<string | null>(null);
  const [devices, setDevices] = useState<DetectedDevice[] | null>(null);
  const [scanError, setScanError] = useState<string | null>(null);
  const [deviceKey, setDeviceKey] = useState<string | null>(null);
  const [snapshot, setSnapshot] = useState<DeviceSnapshot | null>(null);
  const [draft, setDraft] = useState<Lighting>(DEFAULT_LIGHTING);
  const [sent, setSent] = useState<Lighting | null>(null);
  const [lastMode, setLastMode] = useState(DEFAULT_LIGHTING.mode);
  const [originalReady, setOriginalReady] = useState(false);
  const [profiles, setProfiles] = useState<Profiles>(EMPTY_PROFILES);
  const [task, setTask] = useState<Task>("scan");
  const [status, setStatus] = useState<Status | null>(null);

  const device = devices?.find((item) => item.key === deviceKey) ?? null;
  const controllable = device ? canControl(device, catalog) : false;
  const layoutId = resolveLayoutId(device, catalog, device?.layoutId ?? null);
  const effects = useMemo(() => effectsFor(catalog, device, layoutId), [catalog, device, layoutId]);
  const monochrome = isWhiteOnly(catalog, device);
  const layoutReady = !device?.needsLayoutChoice;
  const editing = controllable && layoutReady && task === null;

  const fail = (what: string, error: unknown) => setStatus({ kind: "error", text: `${what}: ${plainError(error)}` });

  /** Shows what the keyboard reported, keeping local values for anything it does not report. */
  const adopt = useCallback((state: DeviceSnapshot, local: Lighting, list: EffectInfo[], colorWritten = false) => {
    const next = lightingFromSnapshot(state, local, list);
    setSnapshot(state);
    setDraft(next);
    setSent(fullyReported(state, list, colorWritten) ? next : null);
    if (next.mode !== OFF_MODE) setLastMode(next.mode);
  }, []);

  const rescan = useCallback(async () => {
    setTask("scan");
    setScanError(null);
    setDevices(null);
    setDeviceKey(null);
    setSnapshot(null);
    setSent(null);
    setOriginalReady(false);
    try {
      const found = await api.scan();
      setDevices(found);
      setDeviceKey(found[0]?.key ?? null);
      setStatus(null);
    } catch (error) {
      setScanError(plainError(error));
      setDevices([]);
    } finally {
      setTask(null);
    }
  }, []);

  useEffect(() => {
    let alive = true;
    (async () => {
      try {
        const [cat, saved] = await Promise.all([api.catalog(), api.loadProfiles()]);
        if (!alive) return;
        setCatalog(cat);
        setProfiles(saved);
      } catch (error) {
        if (alive) setCatalogError(plainError(error));
        return;
      }
      if (alive) await rescan();
    })();
    return () => {
      alive = false;
    };
  }, [rescan]);

  // Whenever a keyboard is selected, read what it currently shows and use that as the draft.
  useEffect(() => {
    if (!deviceKey || !controllable) return;
    let alive = true;
    setTask("read");
    setSnapshot(null);
    setSent(null);
    setStatus(null);
    setOriginalReady(false);
    api
      .readState(deviceKey)
      .then((state) => {
        if (!alive) return;
        adopt(state, draft, effects);
        setOriginalReady(true);
        setStatus(null);
      })
      .catch((error) => {
        if (alive) fail("Не удалось прочитать состояние клавиатуры", error);
      })
      .finally(() => {
        if (alive) setTask((current) => (current === "read" ? null : current));
      });
    return () => {
      alive = false;
    };
    // The draft and effect list are read once per selected keyboard.
  }, [deviceKey, controllable, adopt]);

  const effect = effects.find((item) => item.id === draft.mode) ?? null;
  const unsupported = draft.mode !== OFF_MODE && effect === null;
  const ready = editing && !unsupported;
  // Effects without a brightness setting are always written at full brightness.
  const shown = effect && !effect.brightness ? { ...draft, brightness: MAX_BRIGHTNESS } : draft;

  const patch = (changes: Partial<Lighting>) => setDraft((prev) => ({ ...prev, ...changes }));

  const chooseEffect = (mode: number) => {
    setLastMode(mode);
    patch({ mode });
  };

  const togglePower = () =>
    patch({ mode: draft.mode === OFF_MODE ? supportedMode(effects, lastMode) : OFF_MODE });

  const applyLighting = async () => {
    if (!deviceKey || !ready) return;
    setTask("apply");
    try {
      const result = await api.apply(deviceKey, draft, layoutId ?? undefined);
      setSnapshot(result.state);
      setSent(result.verified ? draft : null);
      setStatus(
        result.verified
          ? { kind: "ok", text: `Клавиатура подтвердила: ${effectName(effects, draft.mode)}.` }
          : {
              kind: "warn",
              text: `Команда отправлена, но клавиатура показала другое состояние: ${effectName(effects, result.state.mode)}.`,
            },
      );
    } catch (error) {
      setSent(null);
      fail("Не удалось применить подсветку", error);
    } finally {
      setTask(null);
    }
  };

  const restoreOriginal = async () => {
    if (!deviceKey || task !== null || !originalReady) return;
    setTask("restore");
    try {
      const result = await api.restore(deviceKey);
      const restoresColor = Boolean(protocolFor(catalog, device)?.restoresColor);
      adopt(result.state, restoresColor || monochrome ? draft : { ...draft, color: VENDOR_RED }, effects, !restoresColor);
      setStatus(
        result.verified
          ? { kind: "ok", text: restoredText(monochrome, restoresColor) }
          : { kind: "warn", text: "Исходный режим отправлен, но клавиатура показала другое состояние." },
      );
    } catch (error) {
      setSent(null);
      fail("Не удалось вернуть исходный режим", error);
    } finally {
      setTask(null);
    }
  };

  const writeSlot = async (slot: number, lighting: Lighting | null) => {
    if (task !== null) return;
    setTask("profile");
    try {
      setProfiles(await api.saveProfile(slot, lighting));
      setStatus(
        lighting
          ? { kind: "ok", text: `Текущий свет сохранён в профиль ${slot}.` }
          : { kind: "info", text: `Профиль ${slot} очищен.` },
      );
    } catch (error) {
      fail(lighting ? "Не удалось сохранить профиль" : "Не удалось очистить профиль", error);
    } finally {
      setTask(null);
    }
  };

  const loadSlot = (slot: number) => {
    const saved = profiles.slots[slot - 1];
    if (!saved) return;
    const known = saved.mode === OFF_MODE || effects.some((item) => item.id === saved.mode);
    setDraft(saved);
    if (known && saved.mode !== OFF_MODE) setLastMode(saved.mode);
    setStatus(
      known
        ? { kind: "info", text: `Профиль ${slot} на пульте. Нажмите «Применить», чтобы отправить его на клавиатуру.` }
        : { kind: "warn", text: `В профиле ${slot} эффект, которого нет у этой клавиатуры. Выберите другой.` },
    );
  };

  const chooseLayout = async (id: string) => {
    if (!deviceKey || !id) return;
    const chosen = device ? { ...device, layoutId: id, needsLayoutChoice: false } : null;
    setDevices((prev) => prev?.map((item) => (chosen && item.key === deviceKey ? chosen : item)) ?? prev);
    // Some layouts number their effects differently, so the reported state is read again with the new list.
    const next = effectsFor(catalog, chosen, id);
    if (snapshot && next.map((item) => item.id).join() !== effects.map((item) => item.id).join()) {
      adopt(snapshot, draft, next);
    }
    try {
      await api.selectLayout(deviceKey, id);
    } catch (error) {
      fail("Не удалось запомнить раскладку", error);
    }
  };

  return {
    catalog, catalogError, devices, scanError, device, controllable, layoutId, layoutReady,
    effects, effect, monochrome, unsupported, snapshot, draft, profiles, task, status,
    originalReady, editing, ready,
    shown,
    sync: (sent === null ? "unknown" : sameLighting(sent, draft) ? "same" : "changed") as SyncState,
    setDeviceKey, rescan, patch, chooseEffect, togglePower, applyLighting, restoreOriginal,
    saveSlot: (slot: number) => writeSlot(slot, draft),
    clearSlot: (slot: number) => writeSlot(slot, null),
    loadSlot, chooseLayout,
  };
}

/** White-only keyboards: no effect of their protocol accepts or cycles colours. */
function isWhiteOnly(catalog: CatalogSnapshot | null, device: DetectedDevice | null): boolean {
  const protocol = protocolFor(catalog, device);
  return Boolean(protocol && protocol.effects.every((effect) => !effect.color));
}

export type Keyboard = ReturnType<typeof useKeyboard>;
