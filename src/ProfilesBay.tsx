import { OFF_MODE, rgbToHex, type EffectInfo, type Profiles } from "./api";
import { ClearIcon, SaveIcon } from "./Icons";
import { effectName } from "./useKeyboard";

interface Props {
  profiles: Profiles;
  effects: EffectInfo[];
  monochrome: boolean;
  disabled: boolean;
  onLoad: (slot: number) => void;
  onSave: (slot: number) => void;
  onClear: (slot: number) => void;
}

/** Three lighting profiles stored on this computer. */
export function ProfilesBay({ profiles, effects, monochrome, disabled, onLoad, onSave, onClear }: Props) {
  return (
    <section className="bay bay-profiles" aria-labelledby="profiles-label">
      <h2 className="bay-title" id="profiles-label">
        Профили
      </h2>
      <ul className="slots">
        {profiles.slots.map((saved, index) => {
          const slot = index + 1;
          const known = !saved || saved.mode === OFF_MODE || effects.some((effect) => effect.id === saved.mode);
          const name = saved && known ? effectName(effects, saved.mode) : saved ? "Эффекта нет в этой модели" : "Пусто";
          const tinted = saved && saved.mode !== OFF_MODE && !monochrome;
          return (
            <li key={slot} className="slot">
              <button
                type="button"
                className="slot-load"
                onClick={() => onLoad(slot)}
                disabled={disabled || !saved}
                title={saved ? "Поставить на пульт" : undefined}
              >
                <span className="slot-number">{slot}</span>
                <span className="slot-text">
                  <span className="slot-name">{name}</span>
                  {saved && saved.mode !== OFF_MODE ? (
                    <span className="slot-levels">
                      яркость {saved.brightness}, скорость {saved.speed}
                    </span>
                  ) : null}
                </span>
                {tinted ? (
                  <span className="slot-color" style={{ background: rgbToHex(saved.color) }} aria-hidden="true" />
                ) : null}
              </button>
              <button
                type="button"
                className="icon-btn"
                onClick={() => onSave(slot)}
                disabled={disabled}
                aria-label={`Сохранить текущий свет в профиль ${slot}`}
                title="Сохранить текущий свет"
              >
                <SaveIcon width={16} height={16} />
              </button>
              <button
                type="button"
                className="icon-btn"
                onClick={() => onClear(slot)}
                disabled={disabled || !saved}
                aria-label={`Очистить профиль ${slot}`}
                title="Очистить профиль"
              >
                <ClearIcon width={16} height={16} />
              </button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
