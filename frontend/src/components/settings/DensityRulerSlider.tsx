import { useMemo, type CSSProperties } from "react";

export interface DensityRulerSliderProps {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  onChange: (value: number) => void;
  formatValue: (value: number) => string;
  ariaLabel: string;
  minLabel?: string;
  maxLabel?: string;
  disabled?: boolean;
  /** 刻度总数上限（默认按步数计算，最多 21 格） */
  maxTicks?: number;
}

function decimalsOf(step: number): number {
  const s = String(step);
  const dot = s.indexOf(".");
  return dot === -1 ? 0 : s.length - dot - 1;
}

/** 带刻度尺的连续滑块：主系数与区域微调共用，刻度呈现节奏与范围。 */
export function DensityRulerSlider({
  label,
  value,
  min,
  max,
  step,
  onChange,
  formatValue,
  ariaLabel,
  minLabel,
  maxLabel,
  disabled = false,
  maxTicks = 21,
}: DensityRulerSliderProps) {
  const { fillPercent, ticks, currentIndex, majorEvery } = useMemo(() => {
    const total = Math.max(1, Math.round((max - min) / step));
    const safeValue = Math.min(max, Math.max(min, value));
    const percent = ((safeValue - min) / (max - min)) * 100;
    const tickCount = Math.min(maxTicks, total + 1);
    const every = tickCount > 12 ? 5 : tickCount > 8 ? 2 : 1;
    const list: { index: number; major: boolean }[] = [];
    for (let i = 0; i < tickCount; i++) {
      list.push({ index: i, major: i % every === 0 || i === tickCount - 1 });
    }
    return {
      fillPercent: Math.max(0, Math.min(100, percent)),
      ticks: list,
      currentIndex: Math.round((safeValue - min) / step),
      majorEvery: every,
    };
  }, [max, maxTicks, min, step, value]);

  const handleChange = (raw: string) => {
    const n = Number(raw);
    if (!Number.isFinite(n)) return;
    const snapped = Math.round(n / step) * step;
    const fixed = Number(snapped.toFixed(decimalsOf(step)));
    onChange(Math.min(max, Math.max(min, fixed)));
  };

  const style = { "--fill": `${fillPercent}%` } as CSSProperties;

  return (
    <div className="drs">
      <div className="drs__head">
        <span className="drs__name">{label}</span>
        <span className="drs__value" aria-live="polite">
          {formatValue(value)}
        </span>
      </div>
      <div className="drs__track-wrap">
        <input
          type="range"
          className="drs__input"
          min={min}
          max={max}
          step={step}
          value={Math.min(max, Math.max(min, value))}
          disabled={disabled}
          onChange={(e) => handleChange(e.target.value)}
          aria-label={ariaLabel}
          aria-valuetext={formatValue(value)}
          style={style}
          data-major-every={majorEvery}
        />
        <div className="drs__ruler" aria-hidden>
          {ticks.map((tick) => (
            <span
              key={tick.index}
              className={`drs__tick${tick.major ? " drs__tick--major" : ""}${
                tick.index <= currentIndex ? " is-past" : ""
              }`}
            />
          ))}
        </div>
      </div>
      {minLabel || maxLabel ? (
        <div className="drs__footer" aria-hidden>
          <span>{minLabel ?? ""}</span>
          <span>{maxLabel ?? ""}</span>
        </div>
      ) : null}
    </div>
  );
}