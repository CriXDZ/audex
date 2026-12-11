import { motion } from "motion/react";
import { HiOutlineFolder } from "react-icons/hi2";
import { shortenFolderLabel } from "../../lib/format";
import { SPRING_CONTROL } from "../../lib/motion";

interface DestinationPickerProps {
  destinationDir: string;
  disabled: boolean;
  onPick: () => void;
}

export function DestinationPicker({
  destinationDir,
  disabled,
  onPick
}: DestinationPickerProps) {
  const shortLabel = destinationDir ? shortenFolderLabel(destinationDir) : "Descargas";

  return (
    <section className="px-[22px] py-[11px]">
      <div className="mb-[7px] flex min-h-[18px] items-center justify-between">
        <span className="text-[11.5px] font-semibold uppercase tracking-[0.04em] text-[var(--text-secondary)]">
          Guardar en
        </span>
      </div>
      <motion.button
        type="button"
        disabled={disabled}
        title={destinationDir || "Cambiar carpeta de destino"}
        whileHover={disabled ? undefined : { scale: 1.008 }}
        whileTap={disabled ? undefined : { scale: 0.97 }}
        transition={SPRING_CONTROL}
        onClick={onPick}
        style={{ boxShadow: "var(--shadow-card)" }}
        className="flex h-9 w-full items-center gap-2.5 rounded-[10px] border border-[var(--border-hairline)] bg-[var(--surface-card)] pr-1.5 pl-3 text-left transition-colors hover:border-[var(--border-strong)] hover:bg-[var(--surface-card-hover)] disabled:opacity-50"
      >
        <HiOutlineFolder className="h-4 w-4 shrink-0 text-[var(--text-tertiary)]" />
        <span className="tabular-mono min-w-0 flex-1 truncate text-[12px] text-[var(--text-secondary)]">
          {shortLabel}
        </span>
        <span className="shrink-0 rounded-md border border-[var(--border-hairline)] bg-[var(--surface-card-active)] px-[9px] py-[3px] text-[11.5px] font-medium text-[var(--text-primary)]">
          Cambiar
        </span>
      </motion.button>
    </section>
  );
}
