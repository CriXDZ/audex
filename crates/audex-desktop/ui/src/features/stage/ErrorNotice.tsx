import { motion } from "motion/react";
import { HiXMark } from "react-icons/hi2";
import { SPRING_CONTROL, SPRING_STAGE } from "../../lib/motion";
import type { UserFacingError } from "../../services/contracts";

interface ErrorNoticeProps {
  error: UserFacingError;
  onDismiss: () => void;
}

export function ErrorNotice({ error, onDismiss }: ErrorNoticeProps) {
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
    </motion.div>
  );
}
