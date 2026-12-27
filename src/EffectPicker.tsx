import { memo, useMemo, type KeyboardEvent } from "react";
import type { EffectInfo, Rgb } from "./api";
import { lightFor, thumbCells } from "./effects";

interface ThumbProps {
  effect: EffectInfo;
  color: Rgb;
  monochrome: boolean;
}

const EffectThumb = memo(function EffectThumb({ effect, color, monochrome }: ThumbProps) {
  const cells = useMemo(() => thumbCells(lightFor(effect, color, monochrome)), [effect, color, monochrome]);
  return (
    <span className="thumb" aria-hidden="true">
      {cells.map((cell) => (
        <span key={cell.id} style={{ background: cell.lit, opacity: cell.level }} />
      ))}
    </span>
  );
});

/** Arrow keys follow the visual grid; Home and End jump to its ends. */
function moveFocus(event: KeyboardEvent<HTMLDivElement>) {
  const buttons = Array.from(event.currentTarget.querySelectorAll<HTMLButtonElement>("button:not(:disabled)"));
  const index = buttons.indexOf(document.activeElement as HTMLButtonElement);
  if (index < 0) return;
  const top = buttons[0].offsetTop;
  const columns = buttons.filter((button) => button.offsetTop === top).length;
  const targets: Record<string, number> = {
    ArrowRight: index + 1,
    ArrowLeft: index - 1,
    ArrowDown: index + columns,
    ArrowUp: index - columns,
    Home: 0,
    End: buttons.length - 1,
  };
  if (!(event.key in targets)) return;
  event.preventDefault();
  buttons[targets[event.key]]?.focus();
}

interface Props {
  effects: EffectInfo[];
  mode: number;
  color: Rgb;
  monochrome: boolean;
  disabled: boolean;
  onChoose: (id: number) => void;
}

/** Every effect as a miniature board showing one frame of it. */
export function EffectPicker({ effects, mode, color, monochrome, disabled, onChoose }: Props) {
  const current = effects.some((effect) => effect.id === mode) ? mode : effects[0]?.id;
  return (
    <section className="bay bay-effects" aria-labelledby="effects-label">
      <h2 className="bay-title" id="effects-label">
        Эффект
      </h2>
      <div className="effect-grid" role="listbox" aria-labelledby="effects-label" onKeyDown={moveFocus}>
        {effects.map((effect) => (
          <button
            key={effect.id}
            type="button"
            role="option"
            className="effect"
            aria-selected={mode === effect.id}
            tabIndex={effect.id === current ? 0 : -1}
            onClick={() => onChoose(effect.id)}
            disabled={disabled}
            title={effect.name}
          >
            <EffectThumb effect={effect} color={color} monochrome={monochrome} />
            <span className="effect-name">{effect.name}</span>
          </button>
        ))}
      </div>
    </section>
  );
}
