import { useMemo, type CSSProperties } from "react";
import type { Layout, Lighting } from "./api";
import { alphaFor, deskLight, durationFor, keyGeom, lookFor, motionOf, trimLayout, type EffectLight } from "./effects";

/** Short legends for keys whose vendor label is too long for the keycap. */
const LEGEND_OVERRIDES: Record<string, string> = {
  LShift: "Shift",
  RShift: "Shift",
  LCtrl: "Ctrl",
  LWin: "Win",
  LAlt: "Alt",
  RAlt: "Alt",
  RCtrl: "Ctrl",
  FN: "Fn",
  Left: "←",
  Down: "↓",
  Right: "→",
  Up: "↑",
  Enter: "↵",
  PrtSc: "Prt",
  SrcLock: "Scr",
  ScrLock: "Scr",
  ScrollLock: "Scr",
  end: "End",
  Pgup: "PgUp",
  Delete: "Del",
  Insert: "Ins",
  CapsLock: "Caps",
  NumLock: "Num",
  "Num /": "/",
  "Num*": "*",
  "Num-": "-",
  "Num+": "+",
  "Num .": ".",
  "><": "<>",
};

function legendFor(label: string): string {
  if (LEGEND_OVERRIDES[label]) return LEGEND_OVERRIDES[label];
  if (/^Num\d$/.test(label)) return label.slice(3);
  return label;
}

function keysWord(count: number): string {
  const n10 = count % 10;
  const n100 = count % 100;
  if (n10 === 1 && n100 !== 11) return "клавиша";
  if (n10 >= 2 && n10 <= 4 && (n100 < 12 || n100 > 14)) return "клавиши";
  return "клавиш";
}

interface Props {
  layout: Layout;
  lighting: Lighting;
  light: EffectLight;
  paused: boolean;
  label?: string;
}

/**
 * The connected layout drawn as a lit keyboard: every key comes from the catalog
 * geometry, and the lighting layer follows the chosen effect, colour, brightness
 * and speed. Purely illustrative, so it is exposed as one image.
 */
export function KeyboardPreview({ layout: drawing, lighting, light, paused, label }: Props) {
  const layout = useMemo(() => trimLayout(drawing), [drawing]);
  const lit = lighting.mode >= 1 && light.plan !== undefined;
  const anim = lit ? motionOf(light).anim : "steady";
  const alpha = lit ? alphaFor(lighting.brightness) : 0;
  const duration = durationFor(lighting.speed);
  const geoms = useMemo(() => layout.keys.map((key) => keyGeom(key, layout)), [layout]);

  const rootStyle = {
    "--dur": `${duration}s`,
    "--lit-alpha": alpha,
    "--ratio": (layout.width / layout.height).toFixed(4),
  } as CSSProperties;

  return (
    <div
      className={`kb${paused ? " is-paused" : ""}`}
      data-anim={anim}
      data-power={lit ? "on" : "off"}
      style={rootStyle}
      role="img"
      tabIndex={0}
      aria-label={`Раскладка ${label ?? layout.device}, ${layout.keys.length} ${keysWord(layout.keys.length)}`}
    >
      <div className="desk-light" style={{ background: deskLight(light) }} aria-hidden="true" />
      <div className="chassis">
        <div className="keys" style={{ aspectRatio: `${layout.width} / ${layout.height}` }}>
          {layout.keys.map((key, index) => {
            const text = legendFor(key.label);
            const look = lookFor(light, geoms[index], duration);
            const fit = Math.max(
              1.2,
              Math.min(key.h * 0.5, (key.w - 4) / (text.length * 0.66)) * (100 / layout.width),
            );
            const style = {
              left: `${(key.x / layout.width) * 100}%`,
              top: `${(key.y / layout.height) * 100}%`,
              width: `${(key.w / layout.width) * 100}%`,
              height: `${(key.h / layout.height) * 100}%`,
              "--lit": look.lit,
              "--delay": look.delay,
              "--peak": look.peak,
              "--fs": `${fit.toFixed(2)}cqw`,
            } as CSSProperties;
            return (
              <span className="key" key={key.id} style={style}>
                <span className="key-lit" />
                <span className="key-legend">{text}</span>
              </span>
            );
          })}
        </div>
      </div>
    </div>
  );
}
