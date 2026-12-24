import type { ReactNode } from "react";

export interface SegmentedOption<T extends string> {
  value: T;
  label: ReactNode;
  /** 可选色点（如主题选项的明暗色） */
  dotColor?: string;
  disabled?: boolean;
  title?: string;
}

export interface SegmentedControlProps<T extends string> {
  value: T;
  onChange: (value: T) => void;
  options: readonly SegmentedOption<T>[];
  ariaLabel: string;
  /** 撑满父容器宽度 */
  block?: boolean;
  className?: string;
}

/** 扁平硬朗的分段控件：无胶囊圆角，选中项以表面色 + 描边表达。 */
export function SegmentedControl<T extends string>({
  value,
  onChange,
  options,
  ariaLabel,
  block = false,
  className,
}: SegmentedControlProps<T>) {
  return (
    <div
      className={`seg${block ? " seg--block" : ""}${className ? ` ${className}` : ""}`}
      role="radiogroup"
      aria-label={ariaLabel}
    >
      {options.map((opt) => {
        const active = opt.value === value;
        return (
          <button
            key={opt.value}
            type="button"
            role="radio"
            aria-checked={active}
            className={`seg__item${active ? " is-active" : ""}`}
            disabled={opt.disabled}
            title={opt.title}
            onClick={() => {
              if (!opt.disabled && opt.value !== value) onChange(opt.value);
            }}
          >
            {opt.dotColor ? (
              <span
                className="seg__dot"
                style={{ background: opt.dotColor }}
                aria-hidden
              />
            ) : null}
            <span className="seg__label">{opt.label}</span>
          </button>
        );
      })}
    </div>
  );
}