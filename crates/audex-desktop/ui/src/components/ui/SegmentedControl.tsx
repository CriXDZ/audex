import { motion } from "motion/react";
import { SPRING_CONTROL, SPRING_INDICATOR } from "../../lib/motion";

interface SegmentedOption<T extends string> {
  value: T;
  label: string;
  badge?: number;
  title?: string;
}

interface SegmentedControlProps<T extends string> {
  layoutGroupId: string;
  ariaLabel: string;
  role?: "radiogroup" | "tablist";
  options: Array<SegmentedOption<T>>;
  value: T;
  onChange: (value: T) => void;
  disabled?: boolean;
  variant?: "titlebar" | "inspector";
}

export function SegmentedControl<T extends string>({
  layoutGroupId,
  ariaLabel,
  role = "radiogroup",
  options,
  value,
  onChange,
  disabled = false,
  variant = "inspector"
}: SegmentedControlProps<T>) {
  const isTitlebar = variant === "titlebar";
  const itemRole = role === "tablist" ? "tab" : "radio";

  const handleKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (disabled) return;
    if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
    const currentIdx = options.findIndex((o) => o.value === value);
    if (currentIdx === -1) return;
    e.preventDefault();
    const step = e.key === "ArrowRight" ? 1 : -1;
    const nextOption = options[(currentIdx + step + options.length) % options.length];
    onChange(nextOption.value);
  };

  return (
    <div
      role={role}
      aria-label={ariaLabel}
      onKeyDown={handleKeyDown}
      className={
        isTitlebar
          ? "relative inline-flex h-[30px] items-center gap-0.5 rounded-[9px] border border-[var(--border-subtle)] bg-[var(--surface-segmented)] p-[3px]"
          : "relative grid h-[32px] items-center rounded-[9.5px] border border-[var(--border-subtle)] bg-[var(--surface-segmented)] p-[3px]"
      }
      style={
        isTitlebar
          ? undefined
          : { gridTemplateColumns: `repeat(${options.length}, minmax(0, 1fr))` }
      }
    >
      {options.map((opt) => {
        const active = opt.value === value;
        const selectedAttr =
          itemRole === "tab" ? { "aria-selected": active } : { "aria-checked": active };

        return (
          <motion.button
            key={opt.value}
            type="button"
            role={itemRole}
            {...selectedAttr}
            disabled={disabled}
            title={opt.title}
            whileTap={disabled ? undefined : { scale: 0.96 }}
            transition={SPRING_CONTROL}
            onClick={() => {
              if (!disabled) onChange(opt.value);
            }}
            className={`relative z-10 inline-flex items-center justify-center gap-1.5 whitespace-nowrap rounded-[7px] transition-colors duration-150 disabled:opacity-50 ${
              isTitlebar
                ? "h-6 px-3 text-[12.5px] font-medium"
                : "h-[26px] truncate px-1 text-[12px]"
            } ${
              active
                ? isTitlebar
                  ? "text-[var(--text-primary)]"
                  : "font-semibold text-[var(--text-primary)]"
                : "font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            }`}
          >
            {active && (
              <motion.span
                layoutId={layoutGroupId}
                aria-hidden="true"
                transition={SPRING_INDICATOR}
                style={{
                  background: "var(--surface-segmented-pill)",
                  boxShadow: "var(--shadow-pill)"
                }}
                className="absolute inset-0 -z-10 rounded-[7px]"
              />
            )}
            <span>{opt.label}</span>
            {opt.badge !== undefined && opt.badge > 0 && (
              <span
                className={`inline-flex h-[17px] min-w-[19px] items-center justify-center rounded-full px-1.5 text-[10.5px] font-semibold leading-none tabular-nums transition-colors duration-150 ${
                  active
                    ? "bg-[var(--badge-bg-active)] text-[var(--badge-fg-active)]"
                    : "bg-[var(--badge-bg)] text-[var(--badge-fg)]"
                }`}
              >
                {opt.badge}
              </span>
            )}
          </motion.button>
        );
      })}
    </div>
  );
}
