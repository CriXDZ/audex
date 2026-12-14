import { motion } from "motion/react";
import { HiXMark } from "react-icons/hi2";
import { SPRING_CONTROL, SPRING_STAGE } from "../../lib/motion";
import type { UserFacingError } from "../../services/contracts";

interface ErrorNoticeProps {
  error: UserFacingError;
  onDismiss: () => void;
  onPickDestination?: () => void;
}

export function ErrorNotice({ error, onDismiss, onPickDestination }: ErrorNoticeProps) {
  return (
    <motion.div
      key="error-notice"
      role="alert"
      initial={{ opacity: 0, y: 12, scale: 0.97 }}
      animate={{ opacity: 1, y: 0, scale: 1 }}
      exit={{ opacity: 0, y: 12, scale: 0.97, pointerEvents: "none" }}
      transition={SPRING_STAGE}
      style={{ boxShadow: "var(--shadow-dock)" }}
      className="glass-surface rounded-2xl border border-[#ff453a]/30 bg-[var(--surface-dock)] px-[18px] py-4 backdrop-blur-xl"
    >
      <div className="flex items-center justify-between gap-2.5">
        <div className="flex items-center gap-2">
          <span className="inline-flex h-[22px] shrink-0 items-center rounded-full bg-[var(--status-err-bg)] px-[9px] text-[11.5px] font-semibold text-[var(--status-err-fg)]">
            {error.headline}
          </span>
          {error.retryable && (
            <span className="inline-flex h-[22px] shrink-0 items-center rounded-full bg-[var(--status-warn-bg)] px-[9px] text-[11.5px] font-semibold text-[var(--status-warn-fg)]">
              Puedes reintentar
            </span>
          )}
        </div>

        <motion.button
          type="button"
          aria-label="Cerrar aviso"
          whileTap={{ scale: 0.92 }}
          transition={SPRING_CONTROL}
          onClick={onDismiss}
          className="inline-flex h-[26px] w-[26px] items-center justify-center rounded-[7px] text-[var(--text-tertiary)] transition-colors hover:bg-[var(--surface-card-hover)] hover:text-[var(--text-primary)]"
        >
          <HiXMark className="h-3.5 w-3.5" />
        </motion.button>
      </div>

      <p className="selectable-text mt-2 mb-0 text-[13px] text-[var(--text-primary)]">
        {error.summary}
      </p>
      {error.remediation && (
        <p className="selectable-text mt-1.5 mb-0 text-[12.5px] text-[var(--text-secondary)]">
          {error.remediation}
        </p>
      )}
      {error.action === "pickDestination" && onPickDestination && (
        <div className="mt-3 flex items-center">
          <motion.button
            type="button"
            whileHover={{ scale: 1.015 }}
            whileTap={{ scale: 0.96 }}
            transition={SPRING_CONTROL}
            onClick={() => {
              onDismiss();
              onPickDestination();
            }}
            style={{ boxShadow: "var(--shadow-card)" }}
            className="inline-flex h-7 items-center justify-center rounded-lg border border-[var(--border-strong)] bg-[var(--surface-card-active)] px-3 text-[12px] font-medium text-[var(--text-primary)] transition-colors hover:bg-[var(--surface-card-hover)]"
          >
            Cambiar carpeta
          </motion.button>
        </div>
      )}
    </motion.div>
  );
}
