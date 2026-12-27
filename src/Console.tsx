import { clampBrightness, clampSpeed, OFF_MODE } from "./api";
import { ColorBay } from "./ColorBay";
import { EffectPicker } from "./EffectPicker";
import { Fader } from "./Fader";
import { ProfilesBay } from "./ProfilesBay";
import type { Keyboard } from "./useKeyboard";

function colorNote({ monochrome, effect }: Keyboard): string | null {
  if (monochrome) return "У этой клавиатуры белая подсветка, цвет не меняется.";
  if (effect && !effect.color) return "Этот эффект сам перебирает цвета.";
  return null;
}

function applyLabel({ task, draft }: Keyboard): string {
  if (task === "apply") return "Применяю…";
  return draft.mode === OFF_MODE ? "Выключить подсветку" : "Применить";
}

function pendingText({ layoutReady, unsupported, sync }: Keyboard): string {
  if (!layoutReady) return "Сначала выберите модель";
  if (unsupported) return "Выберите эффект";
  if (sync === "unknown") return "Не сверено с клавиатурой";
  return sync === "changed" ? "Изменения не отправлены" : "Совпадает с клавиатурой";
}

/** Controls for the draft lighting and the button that sends it. */
export function Console({ keyboard }: { keyboard: Keyboard }) {
  const { draft, effect, effects, monochrome, editing, ready } = keyboard;
  const powerOn = draft.mode !== OFF_MODE;
  return (
    <section className="console" aria-label="Настройки подсветки">
      <EffectPicker
        effects={effects}
        mode={draft.mode}
        color={draft.color}
        monochrome={monochrome}
        disabled={!editing}
        onChoose={keyboard.chooseEffect}
      />
      <ColorBay
        color={draft.color}
        disabled={!editing}
        note={colorNote(keyboard)}
        onChange={(color) => keyboard.patch({ color })}
      />
      <div className="bay bay-faders">
        <Fader
          id="brightness"
          label="Яркость"
          value={keyboard.shown.brightness}
          min={0}
          max={4}
          disabled={!editing}
          note={effect && !effect.brightness ? "Не меняется" : undefined}
          onChange={(value) => keyboard.patch({ brightness: clampBrightness(value) })}
        />
        <Fader
          id="speed"
          label="Скорость"
          value={draft.speed}
          min={1}
          max={4}
          disabled={!editing}
          note={effect && !effect.speed ? "Не меняется" : undefined}
          onChange={(value) => keyboard.patch({ speed: clampSpeed(value) })}
        />
      </div>
      <div className="bay-stack">
        <ProfilesBay
          profiles={keyboard.profiles}
          effects={effects}
          monochrome={monochrome}
          disabled={!editing}
          onLoad={keyboard.loadSlot}
          onSave={(slot) => void keyboard.saveSlot(slot)}
          onClear={(slot) => void keyboard.clearSlot(slot)}
        />
        <div className="master">
          <button
            type="button"
            role="switch"
            aria-checked={powerOn}
            aria-label="Подсветка"
            title={powerOn ? "Выключить подсветку" : "Включить подсветку"}
            className="switch"
            onClick={keyboard.togglePower}
            disabled={!editing}
          >
            <span className="switch-knob" aria-hidden="true" />
          </button>
          <div className="master-send">
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => void keyboard.applyLighting()}
              disabled={!ready}
              title="Ctrl+Enter"
            >
              {applyLabel(keyboard)}
            </button>
            <p className="master-note">{pendingText(keyboard)}</p>
          </div>
        </div>
      </div>
    </section>
  );
}
