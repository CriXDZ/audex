import { AnimatePresence, motion } from "motion/react";
import {
  PiArrowsClockwiseBold,
  PiCheckBold,
  PiDownloadSimpleBold,
  PiXBold
} from "react-icons/pi";
import type { ToastNotification } from "../../hooks/useToast";
import { buildTrackSubtitle } from "../../lib/format";
import { SPRING_CONTROL, SPRING_OVERLAY } from "../../lib/motion";

interface ToastBannerProps {
  toast: ToastNotification | null;
  audioDownloadActive?: boolean;
  onOpen: (trackId: string) => void;
  onReviewUpdate: () => void;
  onRestartUpdate?: () => void;
  onDismiss: () => void;
  onPause: () => void;
  onResume: () => void;
}

export function ToastBanner({
  toast,
  audioDownloadActive = false,
  onOpen,
  onReviewUpdate,
  onRestartUpdate,
  onDismiss,
  onPause,
  onResume
}: ToastBannerProps) {
  const toastKey = toast
    ? toast.kind === "track"
      ? toast.item.trackId
      : `${toast.kind}-${toast.item.version}`
    : null;

  const title = toast
    ? toast.kind === "track"
      ? toast.item.title
      : toast.kind === "update"
        ? "Nueva versión disponible"
        : "Actualización lista"
    : "";

  const subtitle = toast
    ? toast.kind === "track"
      ? buildTrackSubtitle(toast.item.artist, toast.item.formatLabel, toast.item.sizeBytes)
      : toast.kind === "update"
        ? `Audex Studio ${toast.item.version} ya está lista`
        : audioDownloadActive
          ? "Espera a que termine la descarga de audio"
          : `Reinicia para estrenar la versión ${toast.item.version}`
    : "";

  const actionLabel = toast
    ? toast.kind === "track"
      ? "Abrir"
      : toast.kind === "update"
        ? "Revisar"
        : "Reiniciar"
    : "";

  const actionDisabled = toast?.kind === "updateReady" && audioDownloadActive;

  return (
    <AnimatePresence>
      {toast && (
        <motion.aside
          key={toastKey}
          role="status"
          aria-live="polite"
          data-testid={toast.kind === "track" ? "result-toast" : "update-toast"}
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
            className={`inline-flex h-[30px] w-[30px] shrink-0 items-center justify-center rounded-full text-white ${
              toast.kind === "track"
                ? "bg-gradient-to-b from-[#38dc61] to-[#28be4e] shadow-[inset_0_1px_0_rgba(255,255,255,0.32),0_2px_8px_rgba(48,209,88,0.35)]"
                : "bg-gradient-to-b from-[#ff7a45] to-[#f24f13] shadow-[inset_0_1px_0_rgba(255,255,255,0.28),0_2px_8px_rgba(255,90,31,0.28)]"
            }`}
          >
            {toast.kind === "track" ? (
              <PiCheckBold className="h-4 w-4" />
            ) : toast.kind === "update" ? (
              <PiDownloadSimpleBold className="h-4 w-4" />
            ) : (
              <PiArrowsClockwiseBold className="h-4 w-4" />
            )}
          </div>

          <div className="flex min-w-0 flex-1 flex-col gap-0.5">
            <strong className="truncate text-[13px] font-semibold leading-tight text-[var(--text-primary)]">
              {title}
            </strong>
            <span className="truncate text-[11.5px] leading-snug text-[var(--text-secondary)]">
              {subtitle}
            </span>
            {toast.kind === "track" && toast.item.qualityNote && (
              <span
                data-testid="toast-quality-note"
                className={`truncate text-[10.5px] font-medium leading-tight ${
                  toast.item.qualityNote.tone === "warn"
                    ? "text-[var(--status-warn-fg)]"
                    : "text-[var(--status-ready-fg)]"
                }`}
              >
                {toast.item.qualityNote.label}
              </span>
            )}
          </div>

          <div className="flex shrink-0 items-center gap-1.5">
            <motion.button
              type="button"
              disabled={actionDisabled}
              title={
                actionDisabled
                  ? "Espera a que termine la descarga de audio para reiniciar."
                  : undefined
              }
              whileHover={actionDisabled ? undefined : { scale: 1.03 }}
              whileTap={actionDisabled ? undefined : { scale: 0.95 }}
              transition={SPRING_CONTROL}
              onClick={() => {
                if (toast.kind === "track") {
                  onOpen(toast.item.trackId);
                } else if (toast.kind === "update") {
                  onReviewUpdate();
                } else if (!actionDisabled) {
                  onRestartUpdate?.();
                }
              }}
              style={{ boxShadow: "var(--shadow-card)" }}
              className="inline-flex h-[26px] items-center justify-center rounded-full border border-[var(--border-strong)] bg-[var(--surface-card-active)] px-3 text-[11.5px] font-semibold text-[var(--text-primary)] transition-colors hover:bg-[var(--surface-card-hover)] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#ff5a1f] disabled:opacity-45"
            >
              {actionLabel}
            </motion.button>
            <motion.button
              type="button"
              aria-label="Cerrar notificación"
              title="Cerrar"
              whileTap={{ scale: 0.92 }}
              transition={SPRING_CONTROL}
              onClick={onDismiss}
              className="inline-flex h-6 w-6 items-center justify-center rounded-full text-[var(--text-tertiary)] transition-colors hover:bg-[var(--surface-card-hover)] hover:text-[var(--text-primary)] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#ff5a1f]"
            >
              <PiXBold className="h-3.5 w-3.5" />
            </motion.button>
          </div>
        </motion.aside>
      )}
    </AnimatePresence>
  );
}
