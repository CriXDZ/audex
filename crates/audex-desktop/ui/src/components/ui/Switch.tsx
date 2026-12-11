import { motion } from "motion/react";
import { SPRING_CONTROL } from "../../lib/motion";

interface SwitchProps {
  id: string;
  label: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
}

export function Switch({ id, label, checked, disabled = false, onChange }: SwitchProps) {
  return (
    <label
      htmlFor={id}
      className={`flex min-h-[26px] items-center justify-between gap-3 ${
        disabled ? "cursor-not-allowed opacity-70" : "cursor-pointer"
      }`}
    >
      <span className="text-[13px] text-[var(--text-primary)]">{label}</span>
      <motion.span
        whileTap={disabled ? undefined : { scale: 0.95 }}
        transition={SPRING_CONTROL}
        className="relative inline-flex h-[22px] w-[38px] shrink-0 items-center"
      >
        <input
          id={id}
          type="checkbox"
          role="switch"
          aria-checked={checked}
          checked={checked}
          disabled={disabled}
          onChange={(e) => onChange(e.target.checked)}
          className="peer sr-only"
        />
        <span className="relative h-[22px] w-[38px] rounded-full bg-[var(--surface-switch)] transition-colors duration-200 peer-checked:bg-[#ff5a1f] peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-[#ff5a1f]">
          <motion.span
            aria-hidden="true"
            animate={{ x: checked ? 16 : 0 }}
            transition={SPRING_CONTROL}
            className="absolute top-[2px] left-[2px] h-[18px] w-[18px] rounded-full bg-white shadow-[0_1px_3px_rgba(0,0,0,0.32)]"
          />
        </span>
      </motion.span>
    </label>
  );
}
