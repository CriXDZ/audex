import { motion } from "motion/react";
import { HiArrowDownTray } from "react-icons/hi2";
import { SPRING_CONTROL } from "../../lib/motion";
import type { AudioFormat, SourceKind } from "../../services/contracts";

interface PrimaryActionProps {
  sourceKind: SourceKind;
  format: AudioFormat;
  busy: boolean;
  onStart: () => void;
}

export function PrimaryAction({ sourceKind, format, busy, onStart }: PrimaryActionProps) {
  const fmtUpper = format.toUpperCase();
  const label = sourceKind === "url" ? `Descargar ${fmtUpper}` : `Convertir a ${fmtUpper}`;

  return (
    <div className="shrink-0 border-t border-[var(--border-hairline)] bg-[var(--surface-inspector-footer)] px-[22px] pt-2.5 pb-3 transition-colors duration-200">
      <div className="group relative">
        <div
          aria-hidden="true"
          className={`pointer-events-none absolute -inset-x-1 -bottom-1 h-9 rounded-2xl bg-[#ff5a1f]/32 blur-xl transition-opacity duration-300 ${
            busy ? "opacity-35" : "opacity-55 group-hover:opacity-90"
          }`}
        />
        <motion.button
          type="button"
          disabled={busy}
          whileHover={busy ? undefined : { scale: 1.01 }}
          whileTap={busy ? undefined : { scale: 0.97 }}
          transition={SPRING_CONTROL}
          onClick={onStart}
          className="relative z-1 inline-flex h-11 w-full items-center justify-center gap-2.5 rounded-[13px] border border-[#ffa078]/38 border-b-[#822000]/55 bg-gradient-to-b from-[#ff6a33] to-[#f04d12] text-[15px] font-semibold tracking-[-0.01em] text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.28),0_3px_8px_rgba(0,0,0,0.25),0_10px_22px_-10px_rgba(255,90,31,0.55)] transition-[filter] hover:brightness-105 disabled:opacity-50"
        >
          <HiArrowDownTray className="h-[18px] w-[18px]" />
          <span>{label}</span>
        </motion.button>
      </div>
    </div>
  );
}
