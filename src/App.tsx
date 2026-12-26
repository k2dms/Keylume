import { useEffect, useState, type KeyboardEvent as ReactKeyboardEvent } from "react";
import {
  api,
  COLOR_PRESETS,
  DEFAULT_LIGHTING,
  EFFECT_COUNT,
  OFF_MODE,
  VENDOR_RED,
  clampBrightness,
  clampSpeed,
  hexToRgb,
  lightingFromSnapshot,
  protocolFor,
  rgbToHex,
  type CatalogSnapshot,
  type DetectedDevice,
  type DeviceSnapshot,
  type Lighting,
  type Profiles,
  type Rgb,
} from "./api";
import { CatalogDialog } from "./CatalogDialog";
import {
  canControl,
  hasFixedLayout,
  layoutChoicesFor,
  layoutLabel,
  needsLayoutPicker,
  plainError,
  resolveLayoutId,
  supportLabel,
  supportOf,
  userFacingDeviceName,
  type DetectedDeviceView,
} from "./device";
import { KeyboardPreview } from "./KeyboardPreview";
import { ClearIcon, RefreshIcon, SaveIcon } from "./Icons";
import { hslString, swatchFor } from "./effects";

type StatusKind = "ok" | "warn" | "error" | "info";

interface Status {
  kind: StatusKind;
  text: string;
}

type Task = "scan" | "read" | "apply" | "restore" | "profile" | null;

const SLOTS = [1, 2, 3];

function effectName(catalog: CatalogSnapshot | null, mode: number): string {
  if (mode === OFF_MODE) return "Подсветка выключена";
  return catalog?.effects.find((effect) => effect.id === mode)?.name ?? `Эффект ${mode}`;
}

function stateLabel(catalog: CatalogSnapshot | null, snapshot: DeviceSnapshot): string {
  if (snapshot.game) return "игровой режим, Keylume его не меняет";
  if (snapshot.mode === OFF_MODE) return "подсветка выключена";
  const parts = [effectName(catalog, snapshot.mode)];
  if (snapshot.brightness !== null) parts.push(`яркость ${snapshot.brightness} из 4`);
  if (snapshot.speed !== null) parts.push(`скорость ${snapshot.speed} из 4`);
  return parts.join(", ");
}

function listboxKeys(event: ReactKeyboardEvent<HTMLDivElement>) {
  const moves: Record<string, (index: number, count: number) => number> = {
    ArrowDown: (i, n) => (i + 1) % n,
    ArrowRight: (i, n) => (i + 1) % n,
    ArrowUp: (i, n) => (i - 1 + n) % n,
    ArrowLeft: (i, n) => (i - 1 + n) % n,
    Home: () => 0,
    End: (_, n) => n - 1,
  };
  const move = moves[event.key];
  if (!move) return;
  const buttons = Array.from(
    event.currentTarget.querySelectorAll<HTMLButtonElement>("button.effect:not(:disabled)"),
  );
  const index = buttons.indexOf(document.activeElement as HTMLButtonElement);
  if (index < 0) return;
  event.preventDefault();
  buttons[move(index, buttons.length)]?.focus();
}

export default function App() {
  const [catalog, setCatalog] = useState<CatalogSnapshot | null>(null);
  const [catalogError, setCatalogError] = useState<string | null>(null);
  const [devices, setDevices] = useState<DetectedDevice[] | null>(null);
  const [scanError, setScanError] = useState<string | null>(null);
  const [deviceKey, setDeviceKey] = useState<string | null>(null);
  const [snapshot, setSnapshot] = useState<DeviceSnapshot | null>(null);
  const [draft, setDraft] = useState<Lighting>(DEFAULT_LIGHTING);
  const [lastMode, setLastMode] = useState(11);
  const [originalReady, setOriginalReady] = useState(false);
  const [profiles, setProfiles] = useState<Profiles>({ slots: [null, null, null] });
  const [task, setTask] = useState<Task>("scan");
  const [status, setStatus] = useState<Status | null>(null);
  const [modelsOpen, setModelsOpen] = useState(false);
  const [hexText, setHexText] = useState(rgbToHex(DEFAULT_LIGHTING.color));
  const [layoutChoice, setLayoutChoice] = useState<string | null>(null);
  const [layoutConfirmed, setLayoutConfirmed] = useState(false);
  const [previewPaused, setPreviewPaused] = useState(false);

  const rescan = async () => {
    setTask("scan");
    setScanError(null);
    setDevices(null);
    setDeviceKey(null);
    setSnapshot(null);
    setOriginalReady(false);
    try {
      const found = await api.scan();
      setDevices(found);
      setDeviceKey(found.length > 0 ? found[0].key : null);
      setStatus(null);
      if (found.length === 0 || !found.some((item) => canControl(item, catalog))) {
        setTask(null);
      }
    } catch (error) {
      setScanError(plainError(error));
      setDevices([]);
      setTask(null);
    }
  };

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
  }, []);

  const device = (devices?.find((item) => item.key === deviceKey) ?? null) as DetectedDeviceView | null;
  const support = device ? supportOf(device, catalog) : null;
  const controllable = device ? canControl(device, catalog) : false;
  const layoutId = resolveLayoutId(device, catalog, layoutChoice);
  const layout = catalog && layoutId ? catalog.layouts[layoutId] ?? null : null;
  const pickerIds = device && catalog ? layoutChoicesFor(device, catalog) : [];
  const protocol = protocolFor(catalog, device as DetectedDevice | null);
  const availableEffects = protocol?.effects ?? catalog?.effects ?? [];
  const showPicker = Boolean(device && catalog && needsLayoutPicker(device, catalog));

  useEffect(() => {
    setLayoutChoice(device?.layoutId ?? null);
    setLayoutConfirmed(!device?.needsLayoutChoice);
  }, [device?.key, device?.layoutId, device?.needsLayoutChoice]);

  // Whenever a keyboard is selected, read what it currently shows and use that as the draft.
  useEffect(() => {
    if (!deviceKey || !controllable) return;
    let alive = true;
    setTask("read");
    setOriginalReady(false);
    api
      .readState(deviceKey)
      .then((state) => {
        if (!alive) return;
        setSnapshot(state);
        setOriginalReady(true);
        const supported = (mode: number) =>
          protocol ? protocol.effects.some((item) => item.id === mode) : mode >= 1 && mode <= EFFECT_COUNT;
        setDraft((prev) => {
          const fallbackMode = supported(prev.mode) ? prev.mode : 11;
          return lightingFromSnapshot(state, prev.color, fallbackMode, prev.brightness, prev.speed, protocol?.effects);
        });
        if (supported(state.mode)) setLastMode(state.mode);
        else if (protocol) setLastMode((prev) => (supported(prev) ? prev : 11));
        setStatus(null);
      })
      .catch((error) => {
        if (alive) {
          setStatus({ kind: "error", text: `Не удалось прочитать состояние клавиатуры: ${plainError(error)}` });
        }
      })
      .finally(() => {
        if (alive) setTask((current) => (current === "read" ? null : current));
      });
    return () => {
      alive = false;
    };
  }, [deviceKey, controllable]);

  // Keep the hex field in sync when the colour changes from a swatch, picker or profile slot.
  useEffect(() => {
    setHexText(rgbToHex(draft.color));
  }, [draft.color]);

  const effect = draft.mode >= 1 ? availableEffects.find((item) => item.id === draft.mode) ?? null : null;
  const unsupportedEffect = Boolean(protocol) && draft.mode !== OFF_MODE && effect === null;
  const powerOn = draft.mode !== OFF_MODE;
  const speedAvailable = !effect || effect.speed;
  const colorAvailable = !effect || effect.color;
  const busy = task !== null;
  const layoutReady = !device?.needsLayoutChoice || layoutConfirmed;
  const editing = Boolean(deviceKey) && controllable && Boolean(layout) && task === null;
  const ready = editing && layoutReady && !unsupportedEffect;
  const deviceName = device ? userFacingDeviceName(device, catalog, layoutConfirmed ? layoutId : null) : null;
  const pickerValue = device?.needsLayoutChoice && !layoutConfirmed ? "" : (layoutId ?? "");

  const patch = (changes: Partial<Lighting>) => setDraft((prev) => ({ ...prev, ...changes }));

  const chooseEffect = (id: number) => {
    setLastMode(id);
    setDraft((prev) => ({ ...prev, mode: id }));
  };

  const togglePower = () => {
    setDraft((prev) => ({
      ...prev,
      mode:
        prev.mode === OFF_MODE
          ? (lastMode >= 1 &&
              lastMode <= EFFECT_COUNT &&
              (!protocol || protocol.effects.some((item) => item.id === lastMode))
              ? lastMode
              : 11)
          : OFF_MODE,
    }));
  };

  const chooseColor = (color: Rgb) => setDraft((prev) => ({ ...prev, color }));

  const handleHex = (value: string) => {
    setHexText(value);
    const rgb = hexToRgb(value);
    if (rgb) chooseColor(rgb);
  };

  const applyLighting = async () => {
    if (!deviceKey || task !== null || !layoutReady) return;
    setTask("apply");
    try {
      const result = await api.apply(deviceKey, draft, layoutId ?? undefined);
      setSnapshot(result.state);
      setStatus(
        result.verified
          ? { kind: "ok", text: `Применено и подтверждено клавиатурой: ${effectName(catalog, draft.mode)}.` }
          : {
              kind: "warn",
              text: `Команда отправлена, но клавиатура показала другое состояние: ${effectName(catalog, result.state.mode)}.`,
            },
      );
    } catch (error) {
      setStatus({ kind: "error", text: `Не удалось применить подсветку: ${plainError(error)}` });
    } finally {
      setTask(null);
    }
  };

  const restoreOriginal = async () => {
    if (!deviceKey || task !== null || !originalReady) return;
    setTask("restore");
    try {
      const result = await api.restore(deviceKey);
      setSnapshot(result.state);
      const supported = (mode: number) =>
        protocol ? protocol.effects.some((item) => item.id === mode) : mode >= 1 && mode <= EFFECT_COUNT;
      if (supported(result.state.mode)) setLastMode(result.state.mode);
      setDraft((prev) => {
        const fallbackMode = supported(prev.mode) ? prev.mode : 11;
        return lightingFromSnapshot(
          result.state,
          protocol?.restoresColor ? prev.color : VENDOR_RED,
          fallbackMode,
          prev.brightness,
          prev.speed,
          protocol?.effects,
        );
      });
      setStatus(
        result.verified
          ? {
              kind: "ok",
              text: protocol?.restoresColor
                ? "Исходный режим и цвета клавиатуры возвращены."
                : "Исходный режим возвращён. Базовый цвет сброшен на красный: клавиатура его не сообщает.",
            }
          : { kind: "warn", text: "Исходный режим отправлен, но клавиатура показала другое состояние." },
      );
    } catch (error) {
      setStatus({ kind: "error", text: `Не удалось вернуть исходный режим: ${plainError(error)}` });
    } finally {
      setTask(null);
    }
  };

  const saveSlot = async (slot: number) => {
    if (task !== null) return;
    setTask("profile");
    try {
      const next = await api.saveProfile(slot, draft);
      setProfiles(next);
      setStatus({ kind: "ok", text: `Текущий свет сохранён в слот ${slot}.` });
    } catch (error) {
      setStatus({ kind: "error", text: `Не удалось сохранить профиль: ${plainError(error)}` });
    } finally {
      setTask(null);
    }
  };

  const clearSlot = async (slot: number) => {
    if (task !== null) return;
    setTask("profile");
    try {
      const next = await api.saveProfile(slot, null);
      setProfiles(next);
      setStatus({ kind: "info", text: `Слот ${slot} очищен.` });
    } catch (error) {
      setStatus({ kind: "error", text: `Не удалось очистить слот: ${plainError(error)}` });
    } finally {
      setTask(null);
    }
  };

  const chooseLayout = async (id: string) => {
    if (!id) return;
    setLayoutChoice(id);
    setLayoutConfirmed(true);
    setDevices((prev) =>
      prev?.map((item) =>
        item.key === deviceKey ? { ...item, layoutId: id, needsLayoutChoice: false } : item,
      ) ?? prev,
    );
    if (!deviceKey) return;
    try {
      await api.selectLayout(deviceKey, id);
    } catch (error) {
      setStatus({ kind: "error", text: `Не удалось запомнить раскладку: ${plainError(error)}` });
    }
  };

  const loadSlot = (slot: number) => {
    const saved = profiles.slots[slot - 1];
    if (!saved) return;
    setDraft(saved);
    const unsupported =
      Boolean(protocol) && saved.mode !== OFF_MODE && !availableEffects.some((item) => item.id === saved.mode);
    if (saved.mode >= 1 && !unsupported) setLastMode(saved.mode);
    setStatus(
      unsupported
        ? {
            kind: "warn",
            text: `Слот ${slot} содержит эффект, которого нет у этой клавиатуры. Выберите другой эффект.`,
          }
        : {
            kind: "info",
            text: `Слот ${slot} загружен в панель. Нажмите «Применить», чтобы отправить его на клавиатуру.`,
          },
    );
  };

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Enter" || !(event.ctrlKey || event.metaKey)) return;
      if (modelsOpen || !ready) return;
      event.preventDefault();
      void applyLighting();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const slotSummary = (slot: number) => {
    const saved = profiles.slots[slot - 1] ?? null;
    if (!saved) return null;
    const on = saved.mode !== OFF_MODE;
    return {
      saved,
      name: effectName(catalog, saved.mode),
      swatch: hslString(saved.color),
      brightness: on ? `${saved.brightness} из 4` : "выкл.",
      speed: on ? `${saved.speed} из 4` : "нет",
    };
  };

  const stateText = snapshot ? stateLabel(catalog, snapshot) : "состояние ещё не прочитано";
  const appliedMatchesDraft =
    snapshot !== null &&
    powerOn &&
    snapshot.mode === draft.mode &&
    snapshot.brightness === draft.brightness &&
    snapshot.speed === draft.speed;
  const connText = device
    ? task === "apply" || task === "restore" || task === "read"
      ? "Обмен с клавиатурой"
      : "Клавиатура подключена"
    : "Нет связи";
  const defaultStatus = deviceKey && controllable
    ? layoutReady
      ? "Настройте свет и нажмите «Применить». Клавиатура подтвердит результат обратным чтением."
      : "Выберите раскладку клавиатуры, затем нажмите «Применить»."
    : "";

  const loading = !catalogError && !scanError && (!catalog || devices === null);

  return (
    <div className="app">
      <header className="topbar">
        <div className="brand">
          <span className="brand-mark" aria-hidden="true">
            K
          </span>
          <span className="brand-name">Keylume</span>
        </div>

        <div className="topbar-device">
          {device && deviceName ? (
            <>
              <span className="device-name">{deviceName}</span>
              {support ? <span className="chip">{supportLabel(support)}</span> : null}
            </>
          ) : (
            <span className="device-none">
              {task === "scan" || task === "read" || loading ? "Ищу клавиатуру" : "Клавиатура не подключена"}
            </span>
          )}
          {devices && devices.length > 1 ? (
            <select
              className="device-select"
              aria-label="Выбрать клавиатуру"
              value={deviceKey ?? ""}
              onChange={(event) => setDeviceKey(event.target.value)}
              disabled={busy}
            >
              {devices.map((item) => (
                <option key={item.key} value={item.key}>
                  {userFacingDeviceName(item, catalog)}
                </option>
              ))}
            </select>
          ) : null}
        </div>

        <div className="topbar-actions">
          <button type="button" className="btn btn-quiet" onClick={() => setModelsOpen(true)} disabled={!catalog}>
            Модели Machenike
          </button>
          <button
            type="button"
            className="icon-btn"
            onClick={() => void rescan()}
            disabled={task !== null}
            aria-label="Найти клавиатуру заново"
            title="Найти клавиатуру заново"
          >
            <RefreshIcon />
          </button>
        </div>
      </header>

      <main className="workspace">
        {catalogError ? (
          <section className="state-panel" role="alert">
            <h1 className="state-title">Keylume не смог загрузить каталог эффектов</h1>
            <p className="state-text">{catalogError}</p>
            <p className="state-text">Закройте приложение и запустите его снова.</p>
          </section>
        ) : scanError ? (
          <section className="state-panel" role="alert">
            <h1 className="state-title">Не удалось найти клавиатуру</h1>
            <p className="state-text">{scanError}</p>
            <p className="state-text">Если поиск снова не удастся, закройте другие программы подсветки.</p>
            <div className="state-actions">
              <button type="button" className="btn btn-primary" onClick={() => void rescan()}>
                Повторить поиск
              </button>
            </div>
          </section>
        ) : !catalog || devices === null ? (
          <div className="board" aria-busy="true">
            <div className="stage-col">
              <div className="stage-head">
                <div>
                  <h1 className="stage-title">Ищу клавиатуру</h1>
                  <p className="stage-sub">Проверяю подключённые устройства.</p>
                </div>
              </div>
              <div className="skeleton skeleton-stage" aria-hidden="true" />
            </div>
            <div className="panel panel-skeleton" aria-hidden="true">
              <div className="skeleton skeleton-line" />
              <div className="skeleton skeleton-line" />
              <div className="skeleton skeleton-block" />
              <div className="skeleton skeleton-block" />
              <div className="skeleton skeleton-line" />
            </div>
          </div>
        ) : !device ? (
          <section className="state-panel">
            <h1 className="state-title">Клавиатура не найдена</h1>
            <p className="state-text">
              Подключите клавиатуру Machenike кабелем и нажмите «Искать снова». Список моделей открывается кнопкой
              «Модели Machenike».
            </p>
            <div className="state-actions">
              <button type="button" className="btn btn-primary" onClick={() => void rescan()}>
                Искать снова
              </button>
              <button type="button" className="btn" onClick={() => setModelsOpen(true)}>
                Модели Machenike
              </button>
            </div>
          </section>
        ) : !controllable ? (
          <section className="state-panel">
            <h1 className="state-title">{deviceName} пока только в списке</h1>
            <p className="state-text">
              Keylume видит это устройство, но ещё не умеет менять его подсветку. Откройте список моделей, чтобы
              посмотреть, какие клавиатуры уже поддерживаются.
            </p>
            <div className="state-actions">
              <button type="button" className="btn btn-primary" onClick={() => setModelsOpen(true)}>
                Модели Machenike
              </button>
              <button type="button" className="btn" onClick={() => void rescan()}>
                Искать снова
              </button>
            </div>
          </section>
        ) : !layout ? (
          <section className="state-panel">
            <h1 className="state-title">Нет раскладки для предпросмотра</h1>
            <p className="state-text">
              Клавиатура найдена, но в каталоге нет рисунка клавиш. Выберите другую раскладку, если она появится, или
              откройте список моделей.
            </p>
            {showPicker ? (
              <label className="layout-field">
                <span>Раскладка</span>
                <select
                  className="device-select"
                  value={pickerValue}
                  onChange={(event) => void chooseLayout(event.target.value)}
                >
                  {device.needsLayoutChoice && !layoutConfirmed ? (
                    <option value="">Выберите раскладку</option>
                  ) : null}
                  {pickerIds.map((id) => (
                    <option key={id} value={id}>
                      {layoutLabel(catalog, id)}
                    </option>
                  ))}
                </select>
              </label>
            ) : null}
            <div className="state-actions">
              <button type="button" className="btn btn-primary" onClick={() => setModelsOpen(true)}>
                Модели Machenike
              </button>
              <button type="button" className="btn" onClick={() => void rescan()}>
                Искать снова
              </button>
            </div>
          </section>
        ) : (
          <div className="board" aria-busy={task === "apply" || task === "restore"}>
            <section className="stage-col" aria-label="Предпросмотр подсветки">
              <div className="stage-head">
                <div>
                  <h1 className="stage-title">
                    {powerOn ? effectName(catalog, draft.mode) : "Подсветка выключена"}
                  </h1>
                  <p className="stage-sub">
                    {powerOn && effect
                      ? `${effect.original}. Предпросмотр на экране приблизительный.`
                      : "Выберите эффект в панели справа, чтобы включить подсветку снова."}
                  </p>
                </div>
                <p className={`stage-badge${appliedMatchesDraft ? " is-live" : ""}`}>
                  {appliedMatchesDraft ? "Как на клавиатуре" : "Предпросмотр"}
                </p>
              </div>

              {support === "experimental" || (device.needsLayoutChoice && !layoutConfirmed) ? (
                <p className="notice" role="status">
                  {support === "experimental" && device.needsLayoutChoice && !layoutConfirmed
                    ? "Модель ещё не проверена, и Keylume не может отличить её от соседних. Выберите раскладку, затем нажмите «Применить». Сначала попробуйте малую яркость."
                    : support === "experimental"
                      ? hasFixedLayout(device, catalog)
                        ? "Модель определена автоматически. Поддержка этой модели пробная: на устройстве она ещё не проверялась. Сначала попробуйте на малой яркости."
                        : "Эта модель из того же семейства, но ещё не проверена. Сначала попробуйте на малой яркости."
                      : "Keylume не может отличить модель. Выберите раскладку клавиатуры, затем нажмите «Применить»."}
                </p>
              ) : null}

              {showPicker ? (
                <label className="layout-field">
                  <span>Раскладка предпросмотра</span>
                  <select
                    className="device-select"
                    value={pickerValue}
                    onChange={(event) => void chooseLayout(event.target.value)}
                    disabled={task === "apply" || task === "restore"}
                  >
                    {device.needsLayoutChoice && !layoutConfirmed ? (
                      <option value="">Выберите раскладку</option>
                    ) : null}
                    {pickerIds.map((id) => (
                      <option key={id} value={id}>
                        {layoutLabel(catalog, id)}
                      </option>
                    ))}
                  </select>
                </label>
              ) : null}

              <div className="stage">
                <KeyboardPreview
                  layout={layout}
                  lighting={draft}
                  paused={previewPaused}
                  label={layoutId ? layoutLabel(catalog, layoutId) : undefined}
                />
              </div>

              <div className="under-stage">
                <div className="under-actions">
                  <button
                    type="button"
                    className="btn btn-quiet"
                    onClick={() => void restoreOriginal()}
                    disabled={!originalReady || !layoutReady || task !== null}
                    title={
                      originalReady
                        ? "Вернуть режим, который был на клавиатуре до первого изменения"
                        : "Исходный режим ещё не прочитан"
                    }
                  >
                    {task === "restore" ? "Возвращаю…" : "Вернуть исходный режим"}
                  </button>
                  {powerOn ? (
                    <button
                      type="button"
                      className="btn btn-quiet"
                      onClick={() => setPreviewPaused((value) => !value)}
                    >
                      {previewPaused ? "Продолжить предпросмотр" : "Остановить предпросмотр"}
                    </button>
                  ) : null}
                </div>
                <p className="readout">
                  <span className="readout-label">На клавиатуре сейчас</span>
                  <span className="readout-value">{stateText}</span>
                </p>
              </div>

              <section className="profiles" aria-labelledby="profiles-title">
                <div className="profiles-head">
                  <h2 className="section-title" id="profiles-title">
                    Профили
                  </h2>
                  <p className="section-hint">Три слота хранятся на этом компьютере, а не в клавиатуре.</p>
                </div>
                <table className="profiles-table">
                  <thead>
                    <tr>
                      <th scope="col">Слот</th>
                      <th scope="col">Эффект</th>
                      <th scope="col">Яркость</th>
                      <th scope="col">Скорость</th>
                      <th scope="col">Действия</th>
                    </tr>
                  </thead>
                  <tbody>
                    {SLOTS.map((slot) => {
                      const summary = slotSummary(slot);
                      return (
                        <tr key={slot}>
                          <th scope="row">{slot}</th>
                          <td>
                            {summary ? (
                              <button
                                type="button"
                                className="slot-load"
                                onClick={() => loadSlot(slot)}
                                disabled={!editing}
                                title="Загрузить в панель настроек"
                              >
                                <span
                                  className="slot-swatch"
                                  style={{ background: summary.swatch }}
                                  aria-hidden="true"
                                />
                                <span className="slot-effect">{summary.name}</span>
                              </button>
                            ) : (
                              <span className="slot-empty">Пусто</span>
                            )}
                          </td>
                          <td className="num">{summary ? summary.brightness : "нет"}</td>
                          <td className="num">{summary ? summary.speed : "нет"}</td>
                          <td>
                            <div className="slot-tools">
                              <button
                                type="button"
                                className="icon-btn icon-btn-sm"
                                onClick={() => void saveSlot(slot)}
                                disabled={!editing}
                                aria-label={`Сохранить текущий свет в слот ${slot}`}
                                title="Сохранить текущий свет"
                              >
                                <SaveIcon width={16} height={16} />
                              </button>
                              <button
                                type="button"
                                className="icon-btn icon-btn-sm"
                                onClick={() => void clearSlot(slot)}
                                disabled={!editing || !summary}
                                aria-label={`Очистить слот ${slot}`}
                                title="Очистить слот"
                              >
                                <ClearIcon width={16} height={16} />
                              </button>
                            </div>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </section>
            </section>

            <aside className="panel" aria-label="Настройки подсветки">
              <div className="panel-body">
              <div className="panel-section power-row">
                <div>
                  <h2 className="section-title" id="power-label">
                    Подсветка
                  </h2>
                  <p className="section-hint">{powerOn ? "Включена" : "Выключена"}</p>
                </div>
                <button
                  type="button"
                  role="switch"
                  aria-checked={powerOn}
                  aria-labelledby="power-label"
                  className="switch"
                  onClick={togglePower}
                  disabled={!editing}
                >
                  <span className="switch-track" aria-hidden="true">
                    <span className="switch-knob" />
                  </span>
                </button>
              </div>

              <div className="panel-section">
                <div className="section-head">
                  <h2 className="section-title" id="effects-label">
                    Эффект
                  </h2>
                  <span className="section-value">
                    {powerOn
                      ? unsupportedEffect
                        ? "эффект не поддерживается"
                        : `выбран ${draft.mode}-й из ${protocol ? availableEffects.length : EFFECT_COUNT}`
                      : "не выбран"}
                  </span>
                </div>
                <div className="effect-list" role="listbox" aria-labelledby="effects-label" onKeyDown={listboxKeys}>
                  {availableEffects.map((item) => {
                    const selected = draft.mode === item.id;
                    return (
                      <button
                        key={item.id}
                        type="button"
                        role="option"
                        aria-selected={selected}
                        className={`effect${selected ? " is-selected" : ""}`}
                        onClick={() => chooseEffect(item.id)}
                        disabled={!editing}
                      >
                        <span
                          className="effect-swatch"
                          style={{ background: swatchFor(item, draft.color) }}
                          aria-hidden="true"
                        />
                        <span className="effect-name">{item.name}</span>
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="panel-section">
                <div className="section-head">
                  <h2 className="section-title" id="color-label">
                    Цвет
                  </h2>
                  <span className="section-value num">{rgbToHex(draft.color)}</span>
                </div>
                {colorAvailable ? (
                  <>
                    <div className="color-row">
                      <div className="swatches" role="group" aria-labelledby="color-label">
                        {COLOR_PRESETS.map((preset) => {
                          const rgb = hexToRgb(preset.hex);
                          if (!rgb) return null;
                          const active = rgb.r === draft.color.r && rgb.g === draft.color.g && rgb.b === draft.color.b;
                          return (
                            <button
                              key={preset.hex}
                              type="button"
                              className={`swatch${active ? " is-active" : ""}`}
                              style={{ background: preset.hex }}
                              onClick={() => chooseColor(rgb)}
                              disabled={!editing}
                              aria-pressed={active}
                              aria-label={preset.name}
                              title={preset.name}
                            />
                          );
                        })}
                      </div>
                      <div className="color-custom">
                        <input
                          type="color"
                          className="color-picker"
                          value={rgbToHex(draft.color).toLowerCase()}
                          onChange={(event) => {
                            const rgb = hexToRgb(event.target.value);
                            if (rgb) chooseColor(rgb);
                          }}
                          disabled={!editing}
                          aria-label="Свой цвет"
                          title="Свой цвет"
                        />
                        <label className="hex-field">
                          <span className="hex-prefix" aria-hidden="true">
                            #
                          </span>
                          <input
                            type="text"
                            className="hex-input num"
                            value={hexText.replace(/^#/, "")}
                            onChange={(event) => handleHex(event.target.value.replace(/^#/, ""))}
                            onBlur={() => setHexText(rgbToHex(draft.color))}
                            maxLength={6}
                            spellCheck={false}
                            autoComplete="off"
                            aria-label="Цвет в формате HEX, шесть знаков"
                            disabled={!editing}
                          />
                        </label>
                      </div>
                    </div>
                  </>
                ) : (
                  <p className="section-hint">Этот эффект перебирает цвета сам, выбранный цвет к нему не применяется.</p>
                )}
              </div>

              <div className="panel-section sliders">
                <div className="slider-row">
                  <div className="slider-head">
                    <label htmlFor="speed" className="slider-label">
                      Скорость
                    </label>
                    <output htmlFor="speed" className="slider-value num">
                      {draft.speed} из 4
                    </output>
                  </div>
                  <input
                    id="speed"
                    className="range"
                    type="range"
                    min={1}
                    max={4}
                    step={1}
                    value={draft.speed}
                    onChange={(event) => patch({ speed: clampSpeed(Number(event.target.value)) })}
                    disabled={!editing || !speedAvailable}
                    aria-describedby={speedAvailable ? undefined : "speed-note"}
                  />
                  {speedAvailable ? null : (
                    <p className="section-hint" id="speed-note">
                      У постоянного света нет скорости.
                    </p>
                  )}
                </div>
                <div className="slider-row">
                  <div className="slider-head">
                    <label htmlFor="brightness" className="slider-label">
                      Яркость
                    </label>
                    <output htmlFor="brightness" className="slider-value num">
                      {draft.brightness} из 4
                    </output>
                  </div>
                  <input
                    id="brightness"
                    className="range"
                    type="range"
                    min={0}
                    max={4}
                    step={1}
                    value={draft.brightness}
                    onChange={(event) => patch({ brightness: clampBrightness(Number(event.target.value)) })}
                    disabled={!editing}
                  />
                </div>
              </div>
              </div>

              <div className="panel-section panel-apply">
                <button
                  type="button"
                  className="btn btn-primary btn-wide"
                  onClick={() => void applyLighting()}
                  disabled={!ready || task === "apply"}
                  title="Ctrl и Enter отправляют настройки на клавиатуру"
                >
                  {task === "apply" ? "Применяю…" : powerOn ? "Применить" : "Выключить подсветку"}
                </button>
              </div>
            </aside>
          </div>
        )}
      </main>

      <footer className="statusbar">
        <p className="status-conn">{connText}</p>
        <div className={`status-msg${status ? ` is-${status.kind}` : ""}`} role="status" aria-live="polite">
          {status ? status.text : defaultStatus}
        </div>
      </footer>

      <CatalogDialog open={modelsOpen} devices={catalog?.devices ?? []} onClose={() => setModelsOpen(false)} />
    </div>
  );
}
