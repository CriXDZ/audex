import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef } from "react";
import {
  PiArrowsClockwiseBold,
  PiArrowUpRight,
  PiCheckCircleFill,
  PiDownloadSimpleBold,
  PiWarningCircleFill,
  PiWifiSlashBold,
  PiXBold
} from "react-icons/pi";
import audexIconUrl from "../../assets/audex-icon.png";
import type { UpdaterController } from "../../hooks/useUpdater";
import { formatDownloadedMib } from "../../lib/format";
import { SPRING_CONTROL, SPRING_OVERLAY } from "../../lib/motion";
import { audexClient } from "../../services/audexClient";
import { sanitizeUpdateNotes } from "../../services/updater";

interface AboutModalProps {
  open: boolean;
  onClose: () => void;
  updater: UpdaterController;
  audioDownloadActive: boolean;
}

const FOCUSABLE_SELECTOR =
  'button:not(:disabled), [href], input:not(:disabled), [tabindex]:not([tabindex="-1"])';

const DEFAULT_UPDATE_NOTES = "Incluye mejoras de estabilidad y experiencia en Audex Studio.";

function updateStatusText(updater: UpdaterController): string {
  if (updater.status === "error") {
    return updater.errorMessage ?? "No se pudo completar la actualización.";
  }
  if (updater.status === "checking") return "Buscando actualizaciones…";
  if (updater.status === "upToDate") return "Ya tienes la última versión.";
  if (updater.status === "available") {
    return `Nueva versión ${updater.update?.version ?? ""} disponible`;
  }
  if (updater.status === "downloading") {
    return updater.progress.percent === null
      ? "Descargando nueva versión…"
      : `Descargando nueva versión… ${updater.progress.percent}%`;
  }
  if (updater.status === "ready") {
    return (
      updater.errorMessage ?? `Lista para instalar (v${updater.update?.version ?? ""})`
    );
  }
  if (updater.status === "restarting") return "Reiniciando Audex Studio…";
  return "";
}

function updateActionLabel(updater: UpdaterController): string {
  if (updater.status === "checking") return "Buscando…";
  if (updater.status === "available") return "Descargar actualización";
  if (updater.status === "downloading") return "Descargando…";
  if (updater.status === "ready") return "Reiniciar y actualizar";
  if (updater.status === "restarting") return "Reiniciando…";
  if (updater.status === "error" && updater.update) return "Reintentar descarga";
  return "Buscar actualizaciones";
}

export function AboutModal({
  open,
  onClose,
  updater,
  audioDownloadActive
}: AboutModalProps) {
  const dialogRef = useRef<HTMLDivElement | null>(null);
  const primaryActionRef = useRef<HTMLButtonElement | null>(null);
  const closeButtonRef = useRef<HTMLButtonElement | null>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (!open) return;

    previousFocusRef.current =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;

    const focusTimer = window.setTimeout(() => {
      const target =
        primaryActionRef.current && !primaryActionRef.current.disabled
          ? primaryActionRef.current
          : closeButtonRef.current;
      target?.focus();
    }, 0);

    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        onClose();
        return;
      }

      if (event.key !== "Tab") return;
      const container = dialogRef.current;
      if (!container) return;

      const focusables = Array.from(
        container.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)
      ).filter((el) => !el.hasAttribute("hidden") && el.getAttribute("aria-hidden") !== "true");

      if (focusables.length === 0) return;

      const first = focusables[0];
      const last = focusables[focusables.length - 1];
      const active = document.activeElement;

      if (event.shiftKey) {
        if (active === first || !container.contains(active)) {
          event.preventDefault();
          last.focus();
        }
      } else if (active === last || !container.contains(active)) {
        event.preventDefault();
        first.focus();
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.clearTimeout(focusTimer);
      window.removeEventListener("keydown", onKeyDown);
      if (previousFocusRef.current?.isConnected) {
        previousFocusRef.current.focus();
      }
      previousFocusRef.current = null;
    };
  }, [open, onClose]);

  const actionDisabled =
    updater.status === "checking" ||
    updater.status === "downloading" ||
    updater.status === "restarting" ||
    (updater.status === "ready" && audioDownloadActive);

  const isPrimarySignal =
    updater.status === "available" ||
    updater.status === "ready" ||
    (updater.status === "error" && Boolean(updater.update));

  const statusText = updateStatusText(updater);

  const handleUpdateAction = () => {
    if (updater.status === "available" || (updater.status === "error" && updater.update)) {
      void updater.downloadUpdate();
      return;
    }
    if (updater.status === "ready") {
      if (!audioDownloadActive) void updater.restartWithUpdate();
      return;
    }
    if (
      updater.status === "idle" ||
      updater.status === "upToDate" ||
      updater.status === "error"
    ) {
      void updater.checkForUpdates();
    }
  };

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          role="dialog"
          aria-modal="true"
          aria-labelledby="about-modal-title"
          aria-describedby="about-modal-description"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.18 }}
          onClick={(event) => {
            if (event.target === event.currentTarget) onClose();
          }}
          className="fixed inset-0 z-50 flex items-center justify-center bg-[var(--scrim-modal)] p-6 backdrop-blur-xl backdrop-saturate-160"
        >
          <motion.div
            ref={dialogRef}
            initial={{ opacity: 0, y: 8, scale: 0.97 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 8, scale: 0.97 }}
            transition={SPRING_OVERLAY}
            style={{ boxShadow: "var(--shadow-elevated)" }}
            className="glass-surface relative flex max-h-[calc(100vh-48px)] w-full max-w-[384px] flex-col items-center overflow-y-auto overscroll-contain rounded-[22px] border border-[var(--border-strong)] bg-[var(--surface-elevated)] px-8 pt-8 pb-6 text-center backdrop-blur-[32px] backdrop-saturate-180"
          >
            <span
              aria-hidden="true"
              className="pointer-events-none absolute inset-x-10 top-0 h-px bg-gradient-to-r from-transparent via-white/40 to-transparent opacity-60"
            />
            <motion.button
              ref={closeButtonRef}
              type="button"
              aria-label="Cerrar ventana"
              whileTap={{ scale: 0.94 }}
              transition={SPRING_CONTROL}
              onClick={onClose}
              className="absolute top-4 right-4 inline-flex h-[26px] w-[26px] items-center justify-center rounded-[7px] text-[var(--text-tertiary)] transition-colors hover:bg-[var(--surface-card-hover)] hover:text-[var(--text-primary)] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#ff5a1f]"
            >
              <PiXBold className="h-4 w-4" />
            </motion.button>

            <div className="relative mt-1 flex h-[112px] w-[112px] items-center justify-center">
              <span
                aria-hidden="true"
                style={{ background: "var(--halo-ambient)" }}
                className="pointer-events-none absolute h-[136px] w-[136px] rounded-full opacity-70 blur-[30px]"
              />
              <img
                src={audexIconUrl}
                alt="Icono oficial de Audex Studio"
                width={104}
                height={104}
                draggable={false}
                className="relative h-[104px] w-[104px] select-none object-contain"
              />
            </div>

            <h2
              id="about-modal-title"
              className="mt-4 mb-0 text-balance text-[22px] font-semibold leading-[1.15] tracking-[-0.03em] text-[var(--text-primary)]"
            >
              Audex Studio
            </h2>
            <p className="mt-1.5 mb-0 text-[12px] font-medium tracking-[0.01em] text-[var(--text-tertiary)] tabular-nums">
              v0.4.4
            </p>
            <p className="mt-5 mb-0 text-[13px] font-medium text-[var(--text-primary)]">
              Creado por CriXDZ
            </p>
            <p
              id="about-modal-description"
              className="mt-3.5 mb-0 max-w-[304px] text-pretty text-[13px] leading-[1.6] text-[var(--text-secondary)]"
            >
              Nació como una idea en la universidad. Hoy es una realidad hecha con detalle para
              disfrutar la música con calidad real.
            </p>

            <section
              aria-label="Actualizaciones de Audex Studio"
              className="mt-6 flex w-full flex-col items-center gap-3 border-t border-[var(--border-subtle)] pt-5"
            >
              {statusText && (
                <div
                  aria-live="polite"
                  className="flex flex-col items-center gap-1 text-center"
                >
                  <p
                    className={`m-0 inline-flex items-center justify-center gap-1.5 text-[12px] leading-[1.45] font-medium tabular-nums ${
                      updater.status === "error" && updater.errorKind !== "noReleasePublished"
                        ? "text-[var(--status-err-fg)]"
                        : updater.status === "available"
                          ? "text-[var(--text-primary)]"
                          : "text-[var(--text-secondary)]"
                    }`}
                  >
                    {updater.status === "upToDate" && (
                      <PiCheckCircleFill
                        aria-hidden="true"
                        className="h-3.5 w-3.5 shrink-0 text-[#30d158]"
                      />
                    )}
                    {updater.status === "available" && (
                      <span
                        aria-hidden="true"
                        className="h-1.5 w-1.5 shrink-0 rounded-full bg-[#ff5a1f]"
                      />
                    )}
                    {updater.status === "error" &&
                      updater.errorKind === "offline" && (
                        <PiWifiSlashBold
                          aria-hidden="true"
                          className="h-3.5 w-3.5 shrink-0"
                        />
                      )}
                    {updater.status === "error" &&
                      updater.errorKind !== "offline" &&
                      updater.errorKind !== "noReleasePublished" && (
                        <PiWarningCircleFill
                          aria-hidden="true"
                          className="h-3.5 w-3.5 shrink-0"
                        />
                      )}
                    <span>{statusText}</span>
                  </p>

                  {updater.status === "downloading" &&
                    updater.progress.percent === null &&
                    updater.progress.downloadedBytes > 0 && (
                      <span className="tabular-mono text-[11px] text-[var(--text-tertiary)]">
                        {formatDownloadedMib(updater.progress.downloadedBytes)}
                      </span>
                    )}
                </div>
              )}

              {updater.status === "available" && (
                <p className="thin-scrollbar m-0 max-h-[80px] max-w-[308px] overflow-y-auto overscroll-contain whitespace-pre-line text-pretty text-[12px] leading-[1.55] text-[var(--text-secondary)]">
                  {sanitizeUpdateNotes(updater.update?.notes) ?? DEFAULT_UPDATE_NOTES}
                </p>
              )}

              {updater.status === "downloading" && (
                <div
                  role="progressbar"
                  aria-label="Progreso de la actualización"
                  aria-valuemin={0}
                  aria-valuemax={100}
                  aria-valuenow={updater.progress.percent ?? undefined}
                  className="relative h-1 w-full max-w-[248px] overflow-hidden rounded-full bg-[var(--slider-track)]"
                >
                  {updater.progress.percent !== null ? (
                    <div
                      className="h-full w-full origin-left rounded-full bg-[#ff5a1f] transition-transform duration-200 ease-[var(--ease-out)]"
                      style={{
                        transform: `scaleX(${Math.max(0, Math.min(100, updater.progress.percent)) / 100})`
                      }}
                    />
                  ) : (
                    <div className="progress-indeterminate h-full rounded-full bg-gradient-to-r from-[#ff5a1f] to-[#ff8a4c]" />
                  )}
                </div>
              )}

              <motion.button
                ref={primaryActionRef}
                type="button"
                disabled={actionDisabled}
                whileHover={actionDisabled ? undefined : { scale: 1.015 }}
                whileTap={actionDisabled ? undefined : { scale: 0.96 }}
                transition={SPRING_CONTROL}
                onClick={handleUpdateAction}
                style={isPrimarySignal ? undefined : { boxShadow: "var(--shadow-card)" }}
                className={`inline-flex h-8.5 items-center justify-center gap-1.5 rounded-full px-4 text-[12px] transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#ff5a1f] disabled:opacity-45 ${
                  isPrimarySignal
                    ? "border border-[#ffa078]/38 border-b-[#822000]/55 bg-gradient-to-b from-[#ff6a33] to-[#f04d12] font-semibold text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.28),0_4px_12px_-4px_rgba(255,90,31,0.5)] hover:brightness-105"
                    : "border border-[var(--border-hairline)] bg-[var(--surface-card)] font-medium text-[var(--text-primary)] hover:border-[var(--border-strong)] hover:bg-[var(--surface-card-hover)]"
                }`}
              >
                {updater.status === "checking" && (
                  <PiArrowsClockwiseBold
                    aria-hidden="true"
                    className="h-3.5 w-3.5 animate-spin motion-reduce:animate-none"
                  />
                )}
                {updater.status === "available" && (
                  <PiDownloadSimpleBold aria-hidden="true" className="h-3.5 w-3.5" />
                )}
                {(updater.status === "idle" ||
                  updater.status === "upToDate" ||
                  (updater.status === "error" && !updater.update)) && (
                  <PiArrowsClockwiseBold aria-hidden="true" className="h-3.5 w-3.5" />
                )}
                <span>{updateActionLabel(updater)}</span>
              </motion.button>

              {updater.status === "ready" && audioDownloadActive && (
                <p
                  role="alert"
                  className="m-0 max-w-[280px] text-[11.5px] leading-[1.45] text-[var(--status-warn-fg)]"
                >
                  Espera a que termine la descarga de audio para reiniciar.
                </p>
              )}
            </section>

            <div className="mt-6 flex w-full items-center justify-between border-t border-[var(--border-subtle)] pt-4">
              <span className="text-[11px] tracking-[0.01em] text-[var(--text-tertiary)]">
                Apache License 2.0
              </span>
              <motion.button
                type="button"
                aria-label="Abrir repositorio de Audex en GitHub"
                title="Abrir repositorio de Audex en GitHub"
                whileTap={{ scale: 0.96 }}
                transition={SPRING_CONTROL}
                onClick={() => void audexClient.openRepository()}
                className="-mr-2 inline-flex h-7 items-center gap-1 rounded-[7px] px-2 text-[12px] font-medium text-[var(--text-secondary)] transition-colors hover:bg-[var(--surface-card-hover)] hover:text-[var(--text-primary)] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#ff5a1f]"
              >
                GitHub
                <PiArrowUpRight className="h-3.5 w-3.5" />
              </motion.button>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
