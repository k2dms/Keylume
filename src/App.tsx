import { useEffect, useRef, useState, type ReactNode } from "react";
import { CatalogDialog } from "./CatalogDialog";
import { Console } from "./Console";
import { supportLabel, supportOf, userFacingDeviceName } from "./device";
import { RefreshIcon } from "./Icons";
import { LayoutPicker, Stage } from "./Stage";
import { useKeyboard, type Keyboard } from "./useKeyboard";

interface MessageProps {
  title: string;
  alert?: boolean;
  children: ReactNode;
  actions?: ReactNode;
}

function Message({ title, alert, children, actions }: MessageProps) {
  return (
    <section className="message" role={alert ? "alert" : undefined}>
      <h1 className="message-title">{title}</h1>
      {children}
      {actions ? <div className="message-actions">{actions}</div> : null}
    </section>
  );
}

function deviceNameOf({ device, catalog, layoutReady, layoutId }: Keyboard): string | null {
  return device ? userFacingDeviceName(device, catalog, layoutReady ? layoutId : null) : null;
}

function TopBar({ keyboard, onModels }: { keyboard: Keyboard; onModels: () => void }) {
  const { catalog, catalogError, scanError, device, devices, task } = keyboard;
  const name = deviceNameOf(keyboard);
  const missing = catalogError || scanError ? "Нет связи" : devices ? "Клавиатура не подключена" : "Ищу клавиатуру";
  return (
    <header className="topbar">
      <span className="wordmark">Keylume</span>
      <div className="topbar-device">
        {devices && devices.length > 1 ? (
          <select
            className="select"
            aria-label="Выбрать клавиатуру"
            value={device?.key ?? ""}
            onChange={(event) => keyboard.setDeviceKey(event.target.value)}
            disabled={task !== null}
          >
            {devices.map((item) => (
              <option key={item.key} value={item.key}>
                {item.key === device?.key ? name : userFacingDeviceName(item, catalog)}
              </option>
            ))}
          </select>
        ) : (
          <span className="device-name">{name ?? missing}</span>
        )}
        {device ? <span className="device-support">{supportLabel(supportOf(device, catalog))}</span> : null}
      </div>
      <button type="button" className="btn btn-stage" onClick={onModels} disabled={!catalog}>
        Список моделей
      </button>
      <button
        type="button"
        className="icon-btn icon-btn-stage"
        onClick={() => void keyboard.rescan()}
        disabled={task !== null}
        aria-label="Найти клавиатуру заново"
        title="Найти клавиатуру заново"
      >
        <RefreshIcon />
      </button>
    </header>
  );
}

function Workspace({ keyboard, onModels }: { keyboard: Keyboard; onModels: () => void }) {
  const { catalog, catalogError, scanError, device, devices, layoutId } = keyboard;
  const layout = (catalog && layoutId && catalog.layouts[layoutId]) || null;
  const rescan = (label: string, primary: boolean) => (
    <button type="button" className={`btn ${primary ? "btn-primary" : "btn-stage"}`} onClick={() => void keyboard.rescan()}>
      {label}
    </button>
  );
  const models = (primary: boolean) => (
    <button type="button" className={`btn ${primary ? "btn-primary" : "btn-stage"}`} onClick={onModels}>
      Список моделей
    </button>
  );

  if (catalogError) {
    return (
      <Message title="Не удалось загрузить каталог эффектов" alert>
        <p>{catalogError}</p>
        <p>Закройте приложение и запустите его снова.</p>
      </Message>
    );
  }
  if (scanError) {
    return (
      <Message title="Не удалось найти клавиатуру" alert actions={rescan("Повторить поиск", true)}>
        <p>{scanError}</p>
        <p>Если поиск снова не удастся, закройте другие программы подсветки.</p>
      </Message>
    );
  }
  if (!catalog || devices === null) {
    return (
      <section className="message" aria-busy="true">
        <h1 className="message-title">Ищу клавиатуру</h1>
        <p>Проверяю подключённые устройства.</p>
        <div className="skeleton" aria-hidden="true" />
      </section>
    );
  }
  if (!device) {
    return (
      <Message title="Клавиатура не найдена" actions={<>{rescan("Искать снова", true)}{models(false)}</>}>
        <p>Подключите клавиатуру Machenike USB-кабелем и повторите поиск.</p>
      </Message>
    );
  }
  if (!keyboard.controllable) {
    return (
      <Message
        title={`${deviceNameOf(keyboard)}: управление пока недоступно`}
        actions={<>{models(true)}{rescan("Искать снова", false)}</>}
      >
        <p>Keylume видит клавиатуру, но не умеет менять её подсветку. В списке моделей указано, что поддерживается.</p>
      </Message>
    );
  }
  if (!layout) {
    return (
      <Message title="Нет рисунка клавиш для этой модели" actions={<>{models(true)}{rescan("Искать снова", false)}</>}>
        <p>Клавиатура найдена, но без рисунка клавиш Keylume не показывает предпросмотр.</p>
        <LayoutPicker keyboard={keyboard} />
      </Message>
    );
  }
  return (
    <>
      <Stage keyboard={keyboard} layout={layout} />
      <Console keyboard={keyboard} />
    </>
  );
}

function statusText({ task, status, device }: Keyboard): string {
  if (task === "read") return "Читаю состояние клавиатуры…";
  if (task === "apply" || task === "restore") return "Отправляю на клавиатуру…";
  return status?.text ?? (device ? "Клавиатура подключена" : "");
}

/** Controls are disabled while the keyboard is busy; this returns focus to the one that was in use. */
function useKeepFocus(busy: boolean) {
  const last = useRef<HTMLElement | null>(null);
  useEffect(() => {
    const remember = (event: FocusEvent) => {
      last.current = event.target as HTMLElement;
    };
    document.addEventListener("focusin", remember);
    return () => document.removeEventListener("focusin", remember);
  }, []);
  useEffect(() => {
    if (!busy && document.activeElement === document.body && last.current?.isConnected) last.current.focus();
  }, [busy]);
}

export default function App() {
  const keyboard = useKeyboard();
  const [modelsOpen, setModelsOpen] = useState(false);
  const { status, task, ready, applyLighting } = keyboard;

  useKeepFocus(task !== null);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Enter" || !(event.ctrlKey || event.metaKey) || modelsOpen || !ready) return;
      event.preventDefault();
      void applyLighting();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  return (
    <div className="app">
      <TopBar keyboard={keyboard} onModels={() => setModelsOpen(true)} />
      <main className="workspace">
        <Workspace keyboard={keyboard} onModels={() => setModelsOpen(true)} />
      </main>
      <footer className="statusbar">
        <p className={status && task === null ? `is-${status.kind}` : undefined} role="status" aria-live="polite">
          {statusText(keyboard)}
        </p>
      </footer>
      <CatalogDialog open={modelsOpen} devices={keyboard.catalog?.devices ?? []} onClose={() => setModelsOpen(false)} />
    </div>
  );
}
