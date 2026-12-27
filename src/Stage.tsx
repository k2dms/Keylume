import { useState } from "react";
import { OFF_MODE, type DeviceSnapshot, type EffectInfo, type Layout } from "./api";
import { hasFixedLayout, layoutChoicesFor, layoutLabel, supportOf } from "./device";
import { lightFor } from "./effects";
import { KeyboardPreview } from "./KeyboardPreview";
import { effectName, type Keyboard } from "./useKeyboard";

function stateText(effects: EffectInfo[], snapshot: DeviceSnapshot | null): string {
  if (!snapshot) return "состояние ещё не прочитано";
  if (snapshot.game) return "игровой режим, Keylume его не меняет";
  if (snapshot.mode === OFF_MODE) return "подсветка выключена";
  const parts = [effectName(effects, snapshot.mode).toLowerCase()];
  if (snapshot.brightness !== null) parts.push(`яркость ${snapshot.brightness}`);
  if (snapshot.speed !== null) parts.push(`скорость ${snapshot.speed}`);
  return parts.join(", ");
}

function noticeFor(keyboard: Keyboard): string | null {
  const { device, catalog, layoutReady } = keyboard;
  if (!device) return null;
  if (!layoutReady) return "Эта клавиатура не сообщает свою модель. Выберите её, чтобы включить управление.";
  if (supportOf(device, catalog) !== "experimental") return null;
  return hasFixedLayout(device, catalog)
    ? "Модель определена автоматически, но на такой клавиатуре Keylume ещё не проверяли. Начните с малой яркости."
    : "На такой клавиатуре Keylume ещё не проверяли. Начните с малой яркости.";
}

/** Model picker for keyboards that cannot be told apart by their USB id. */
export function LayoutPicker({ keyboard }: { keyboard: Keyboard }) {
  const { device, catalog, layoutId, layoutReady, task } = keyboard;
  if (!device || !catalog) return null;
  const ids = layoutChoicesFor(device, catalog);
  if (layoutReady && ids.length <= 1) return null;
  return (
    <label className="layout-field">
      <span>Модель</span>
      <select
        className="select"
        value={layoutReady ? layoutId ?? "" : ""}
        onChange={(event) => void keyboard.chooseLayout(event.target.value)}
        disabled={task !== null}
      >
        {layoutReady ? null : <option value="">Выберите модель</option>}
        {ids.map((id) => (
          <option key={id} value={id}>
            {layoutLabel(catalog, id)}
          </option>
        ))}
      </select>
    </label>
  );
}

/** The connected keyboard, lit the way the draft settings describe. */
export function Stage({ keyboard, layout }: { keyboard: Keyboard; layout: Layout }) {
  const [paused, setPaused] = useState(false);
  const { catalog, draft, effect, effects, monochrome, layoutId, task, snapshot } = keyboard;
  const powerOn = draft.mode !== OFF_MODE;
  const notice = noticeFor(keyboard);

  return (
    <section className="stage" aria-label="Предпросмотр подсветки">
      <div className="stage-head">
        <div className="stage-titles">
          <h1 className="stage-title">{effectName(effects, draft.mode)}</h1>
          <p className="stage-state">Сейчас на клавиатуре: {stateText(effects, snapshot)}</p>
          {notice ? <p className="stage-notice">{notice}</p> : null}
        </div>
        <div className="stage-tools">
          <LayoutPicker keyboard={keyboard} />
          {powerOn ? (
            <button type="button" className="btn btn-stage" onClick={() => setPaused((value) => !value)}>
              {paused ? "Продолжить показ" : "Остановить показ"}
            </button>
          ) : null}
          <button
            type="button"
            className="btn btn-stage"
            onClick={() => void keyboard.restoreOriginal()}
            disabled={!keyboard.originalReady || !keyboard.layoutReady || task !== null}
            title="Вернуть режим, который был на клавиатуре до первого изменения"
          >
            {task === "restore" ? "Возвращаю…" : "Вернуть как было"}
          </button>
        </div>
      </div>
      <div className="stage-well">
        <KeyboardPreview
          layout={layout}
          lighting={keyboard.shown}
          light={lightFor(effect, draft.color, monochrome)}
          paused={paused}
          label={layoutId ? layoutLabel(catalog, layoutId) : undefined}
        />
      </div>
    </section>
  );
}
