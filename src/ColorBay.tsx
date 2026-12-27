import { useEffect, useState } from "react";
import { COLOR_PRESETS, hexToRgb, rgbToHex, type Rgb } from "./api";

interface Props {
  color: Rgb;
  disabled: boolean;
  /** Why the colour cannot be chosen, when it cannot. */
  note: string | null;
  onChange: (color: Rgb) => void;
}

/** Colour presets, the system picker and a hex field. */
export function ColorBay({ color, disabled, note, onChange }: Props) {
  const hex = rgbToHex(color);
  const [text, setText] = useState(hex.slice(1));

  useEffect(() => setText(hex.slice(1)), [hex]);

  const type = (value: string) => {
    const clean = value.replace(/^#/, "");
    setText(clean);
    const rgb = hexToRgb(clean);
    if (rgb) onChange(rgb);
  };
  const pick = (value: string) => {
    const rgb = hexToRgb(value);
    if (rgb) onChange(rgb);
  };

  return (
    <section className="bay bay-color" aria-labelledby="color-label">
      <h2 className="bay-title" id="color-label">
        Цвет
      </h2>
      {note ? (
        <p className="bay-note">{note}</p>
      ) : (
        <>
          <div className="gels" role="group" aria-labelledby="color-label">
            {COLOR_PRESETS.map((preset) => (
              <button
                key={preset.hex}
                type="button"
                className="gel"
                style={{ background: preset.hex }}
                onClick={() => pick(preset.hex)}
                disabled={disabled}
                aria-pressed={preset.hex.toUpperCase() === hex}
                aria-label={preset.name}
                title={preset.name}
              />
            ))}
          </div>
          <p className="custom-title" id="custom-label">
            Свой цвет
          </p>
          <div className="custom-color" role="group" aria-labelledby="custom-label">
            <input
              type="color"
              className="color-well"
              value={hex.toLowerCase()}
              onChange={(event) => pick(event.target.value)}
              disabled={disabled}
              aria-label="Выбрать на палитре"
              title="Выбрать на палитре"
            />
            <label className="hex">
              <span aria-hidden="true">#</span>
              <input
                type="text"
                value={text}
                onChange={(event) => type(event.target.value)}
                onBlur={() => setText(hex.slice(1))}
                maxLength={7}
                spellCheck={false}
                autoComplete="off"
                aria-label="Цвет в формате HEX, шесть знаков"
                disabled={disabled}
              />
            </label>
          </div>
        </>
      )}
    </section>
  );
}
