import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef } from "react";
import { SPRING_CONTROL, SPRING_OVERLAY } from "../../lib/motion";

interface ConfirmPopoverProps {
  open: boolean;
  title: string;
  description: string;
  confirmLabel: string;
  cancelLabel?: string;
  busy?: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}

export function ConfirmPopover({
  open,
  title,
  description,
  confirmLabel,
  cancelLabel = "Cancelar",
  busy = false,
  onConfirm,
  onCancel
}: ConfirmPopoverProps) {
  const ref = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!open) return;
    const handleOutside = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) {
        onCancel();
      }
    };
    const handleKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        onCancel();
      }
    };
    document.addEventListener("mousedown", handleOutside);
    window.addEventListener("keydown", handleKey);
    return () => {
      document.removeEventListener("mousedown", handleOutside);
      window.removeEventListener("keydown", handleKey);
    };
  }, [open, onCancel]);

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          ref={ref}
          role="dialog"
          aria-label={title}
          initial={{ opacity: 0, y: -6, scale: 0.97 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          exit={{ opacity: 0, y: -4, scale: 0.97 }}
          transition={SPRING_OVERLAY}
          className="glass-surface absolute top-full right-0 z-30 mt-2 w-[238px] rounded-[14px] border border-[var(--border-strong)] bg-[var(--surface-popover)] p-3 backdrop-blur-2xl"
          style={{ transformOrigin: "top right", boxShadow: "var(--shadow-elevated)" }}
        >
          <p className="m-0 text-[12.5px] font-semibold text-[var(--text-primary)]">{title}</p>
          <p className="mt-1 mb-2.5 text-[11.5px] leading-snug text-[var(--text-secondary)]">
            {description}
          </p>
          <div className="flex items-center justify-end gap-1.5">
            <motion.button
              type="button"
              disabled={busy}
              whileTap={{ scale: 0.96 }}
              transition={SPRING_CONTROL}
              onClick={onCancel}
              className="h-7 rounded-lg border border-[var(--border-hairline)] bg-[var(--surface-card)] px-2.5 text-[11.5px] font-medium text-[var(--text-secondary)] transition-colors hover:bg-[var(--surface-card-hover)] hover:text-[var(--text-primary)]"
            >
              {cancelLabel}
            </motion.button>
            <motion.button
              type="button"
              disabled={busy}
              whileTap={busy ? undefined : { scale: 0.96 }}
              transition={SPRING_CONTROL}
              onClick={onConfirm}
              className="h-7 rounded-lg border border-[#ff453a]/40 bg-[#ff453a]/90 px-2.5 text-[11.5px] font-semibold text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.2)] transition-[filter] hover:brightness-110 disabled:opacity-50"
            >
              {busy ? "Moviendo..." : confirmLabel}
            </motion.button>
          </div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
