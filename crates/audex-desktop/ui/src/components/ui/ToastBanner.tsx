import { AnimatePresence, motion } from "motion/react";
import { HiCheck, HiXMark } from "react-icons/hi2";
import { buildTrackSubtitle } from "../../lib/format";
import { SPRING_CONTROL, SPRING_OVERLAY } from "../../lib/motion";
import type { CompletedTrack } from "../../services/contracts";

interface ToastBannerProps {
  toast: CompletedTrack | null;
  onOpen: (trackId: string) => void;
  onDismiss: () => void;
  onPause: () => void;
  onResume: () => void;
}

export function ToastBanner({
  toast,
  onOpen,
  onDismiss,
  onPause,
  onResume
}: ToastBannerProps) {
  return (
    <AnimatePresence>
      {toast && (
        <motion.aside
          key={toast.trackId}
          role="status"
          aria-live="polite"
          data-testid="result-toast"
          initial={{ opacity: 0, x: 18, y: -6, scale: 0.97 }}
          animate={{ opacity: 1, x: 0, y: 0, scale: 1 }}
          exit={{ opacity: 0, x: 18, y: -6, scale: 0.97 }}
          transition={SPRING_OVERLAY}
          onMouseEnter={onPause}
          onMouseLeave={onResume}
          onFocusCapture={onPause}
          onBlurCapture={(e) => {
            if (!e.currentTarget.contains(e.relatedTarget as Node | null)) {
              onResume();
            }
          }}
          className="glass-surface fixed top-[56px] right-[16px] z-45 flex w-[min(356px,calc(100vw-32px))] items-center gap-[11px] rounded-2xl border border-[var(--border-hairline)] bg-[var(--surface-elevated)] px-[13px] py-[11px] backdrop-blur-2xl backdrop-saturate-160"
          style={{ transformOrigin: "top right", boxShadow: "var(--shadow-elevated)" }}
        >
          <div
            aria-hidden="true"
            className="inline-flex h-[30px] w-[30px] shrink-0 items-center justify-center rounded-full bg-gradient-to-b from-[#38dc61] to-[#28be4e] text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.32),0_2px_8px_rgba(48,209,88,0.35)]"
          >
            <HiCheck className="h-4 w-4" />
          </div>

          <div className="flex min-w-0 flex-1 flex-col gap-0.5">
            <strong className="truncate text-[13px] font-semibold leading-tight text-[var(--text-primary)]">
              {toast.title}
            </strong>
            <span className="tabular-mono truncate text-[11.5px] leading-snug text-[var(--text-secondary)]">
              {buildTrackSubtitle(toast.artist, toast.formatLabel, toast.sizeBytes)}
            </span>
          </div>

          <div className="flex shrink-0 items-center gap-1.5">
            <motion.button
              type="button"
              whileHover={{ scale: 1.03 }}
              whileTap={{ scale: 0.95 }}
              transition={SPRING_CONTROL}
              onClick={() => onOpen(toast.trackId)}
              style={{ boxShadow: "var(--shadow-card)" }}
              className="inline-flex h-[26px] items-center justify-center rounded-full border border-[var(--border-strong)] bg-[var(--surface-card-active)] px-3 text-[11.5px] font-semibold text-[var(--text-primary)] transition-colors hover:bg-[var(--surface-card-hover)]"
            >
              Abrir
            </motion.button>
            <motion.button
              type="button"
              aria-label="Cerrar notificación"
              title="Cerrar"
              whileTap={{ scale: 0.92 }}
              transition={SPRING_CONTROL}
              onClick={onDismiss}
              className="inline-flex h-6 w-6 items-center justify-center rounded-full text-[var(--text-tertiary)] transition-colors hover:bg-[var(--surface-card-hover)] hover:text-[var(--text-primary)]"
            >
              <HiXMark className="h-3.5 w-3.5" />
            </motion.button>
          </div>
        </motion.aside>
      )}
    </AnimatePresence>
  );
}
