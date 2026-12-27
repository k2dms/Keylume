import type { CSSProperties } from "react";

interface Props {
  id: string;
  label: string;
  value: number;
  min: number;
  max: number;
  disabled: boolean;
  /** Shown when the selected effect has no such setting. */
  note?: string;
  onChange: (value: number) => void;
}

/** Vertical stepped slider with its scale, like a channel on a lighting desk. */
export function Fader({ id, label, value, min, max, disabled, note, onChange }: Props) {
  const steps = Array.from({ length: max - min + 1 }, (_, index) => max - index);
  const fill = (value - min) / (max - min);
  return (
    <div className="fader">
      <label htmlFor={id} className="fader-label">
        {label}
      </label>
      <div className="fader-body" style={{ "--fill": fill } as CSSProperties}>
        <input
          id={id}
          className="fader-input"
          type="range"
          min={min}
          max={max}
          step={1}
          value={value}
          onChange={(event) => onChange(Number(event.target.value))}
          disabled={disabled || Boolean(note)}
          aria-orientation="vertical"
          aria-valuetext={`${value} из ${max}`}
          aria-describedby={note ? `${id}-note` : undefined}
        />
        <div className="fader-scale" aria-hidden="true">
          {steps.map((step) => (
            <span key={step} className={step === value && !note ? "is-current" : undefined}>
              {step}
            </span>
          ))}
        </div>
      </div>
      {note ? (
        <p className="fader-note" id={`${id}-note`}>
          {note}
        </p>
      ) : null}
    </div>
  );
}
