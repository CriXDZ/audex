import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import {
  HiChevronDown,
  HiFolder,
  HiGlobeAlt,
  HiMusicalNote,
  HiXMark
} from "react-icons/hi2";
import { SPRING_CONTROL, SPRING_OVERLAY } from "../../lib/motion";
import type { HealthItem, HealthSeverity, RepairUpdate, SystemHealth } from "../../services/contracts";

interface EngineStatusModalProps {
  open: boolean;
  health: SystemHealth | null;
  isChecking: boolean;
  isRepairing: boolean;
  repairUpdate: RepairUpdate | null;
  onClose: () => void;
  onRefresh: () => Promise<void>;
  onRepair: () => Promise<void>;
}

const BADGE_STYLE: Record<HealthSeverity, string> = {
  ready: "bg-[var(--status-ready-bg)] text-[var(--status-ready-fg)]",
  attention: "bg-[var(--status-warn-bg)] text-[var(--status-warn-fg)]",
  missing: "bg-[var(--status-err-bg)] text-[var(--status-err-fg)]"
};

const ICON_BG_STYLE: Record<HealthSeverity, string> = {
  ready: "bg-[var(--status-ready-bg)] text-[var(--status-ready-fg)]",
  attention: "bg-[var(--status-warn-bg)] text-[var(--status-warn-fg)]",
  missing: "bg-[var(--status-err-bg)] text-[var(--status-err-fg)]"
};

function renderItemIcon(item: HealthItem) {
  if (item.title.toLowerCase().includes("audio")) {
    return <HiMusicalNote className="h-[15px] w-[15px]" />;
  }
  if (item.title.toLowerCase().includes("web")) {
    return <HiGlobeAlt className="h-[15px] w-[15px]" />;
  }
  return <HiFolder className="h-[15px] w-[15px]" />;
}

export function EngineStatusModal({
  open,
  health,
  isChecking,
  isRepairing,
  repairUpdate,
  onClose,
  onRefresh,
  onRepair
}: EngineStatusModalProps) {
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, onClose]);

  const handleCopy = async () => {
    if (!health) return;
    try {
      await navigator.clipboard.writeText(health.plainSummaryText);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1600);
    } catch {
      setCopied(false);
    }
  };

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          role="dialog"
          aria-modal="true"
          aria-labelledby="engine-modal-title"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.18 }}
          onClick={(e) => {
            if (e.target === e.currentTarget) onClose();
          }}
          className="fixed inset-0 z-50 flex items-center justify-center bg-[var(--scrim-modal)] p-6 backdrop-blur-xl backdrop-saturate-160"
        >
          <motion.div
            initial={{ opacity: 0, y: 10, scale: 0.97 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 8, scale: 0.97 }}
            transition={SPRING_OVERLAY}
            style={{ boxShadow: "var(--shadow-elevated)" }}
            className="glass-surface flex max-h-[calc(100vh-48px)] w-full max-w-[520px] flex-col gap-4 overflow-y-auto rounded-[18px] border border-[var(--border-strong)] bg-[var(--surface-elevated)] px-6 py-[22px] backdrop-blur-2xl"
          >
            <div className="flex items-start justify-between gap-3">
              <div>
                <h2
                  id="engine-modal-title"
                  className="m-0 text-[17px] font-semibold tracking-[-0.02em] text-[var(--text-primary)]"
                >
                  Estado del motor
                </h2>
                <p className="mt-1 mb-0 text-[13px] text-[var(--text-secondary)]">
                  {health?.summary ?? "Comprobando herramientas de audio..."}
                </p>
              </div>
              <motion.button
                type="button"
                aria-label="Cerrar ventana"
                whileTap={{ scale: 0.94 }}
                transition={SPRING_CONTROL}
                onClick={onClose}
                className="inline-flex h-[26px] w-[26px] items-center justify-center rounded-[7px] text-[var(--text-tertiary)] transition-colors hover:bg-[var(--surface-card-hover)] hover:text-[var(--text-primary)]"
              >
                <HiXMark className="h-4 w-4" />
              </motion.button>
            </div>

            {health && health.items.length > 0 && (
              <div className="overflow-hidden rounded-xl border border-[var(--border-hairline)] bg-[var(--surface-card)]">
                {health.items.map((item, idx) => (
                  <div
                    key={item.key}
                    className={`flex items-center gap-3 px-3.5 py-[11px] ${
                      idx > 0 ? "border-t border-[var(--border-subtle)]" : ""
                    }`}
                  >
                    <span
                      className={`inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-[7px] ${ICON_BG_STYLE[item.severity]}`}
                    >
                      {renderItemIcon(item)}
                    </span>
                    <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                      <span className="text-[13px] font-semibold text-[var(--text-primary)]">
                        {item.title}
                      </span>
                      <span className="truncate text-[12px] text-[var(--text-secondary)]">
                        {item.description}
                      </span>
                    </div>
                    <span
                      className={`inline-flex h-[22px] shrink-0 items-center rounded-full px-[9px] text-[11.5px] font-semibold ${BADGE_STYLE[item.severity]}`}
                    >
                      {item.badge}
                    </span>
                  </div>
                ))}
              </div>
            )}

            {health && health.items.length > 0 && (
              <details className="group text-[12.5px] text-[var(--text-secondary)]">
                <summary className="flex cursor-pointer list-none items-center justify-between py-1 font-medium text-[var(--text-secondary)] transition-colors hover:text-[var(--text-primary)]">
                  <span>Ver detalles del sistema</span>
                  <HiChevronDown className="h-3.5 w-3.5 text-[var(--text-tertiary)] transition-transform duration-200 group-open:rotate-180" />
                </summary>
                <div className="mt-2 flex flex-col gap-2">
                  <div className="flex justify-end">
                    <motion.button
                      type="button"
                      whileTap={{ scale: 0.96 }}
                      transition={SPRING_CONTROL}
                      onClick={() => void handleCopy()}
                      className="inline-flex h-[26px] items-center rounded-[7px] border border-[var(--border-hairline)] bg-[var(--surface-card)] px-2.5 text-[11.5px] font-medium text-[var(--text-primary)] transition-colors hover:bg-[var(--surface-card-hover)]"
                    >
                      {copied ? "Copiado" : "Copiar resumen"}
                    </motion.button>
                  </div>
                  {health.items.map((item) => (
                    <div
                      key={item.key}
                      className="rounded-[11px] border border-[var(--border-hairline)] bg-[var(--surface-well)] p-3"
                    >
                      <div className="mb-2 flex items-center justify-between gap-2 text-[12.5px] font-semibold text-[var(--text-primary)]">
                        <span>{item.title}</span>
                        <span className="tabular-mono text-[var(--text-tertiary)]">
                          {item.detailsVersion}
                        </span>
                      </div>
                      {item.checks.map((c) => (
                        <div
                          key={c.label}
                          className="flex items-center justify-between gap-3 py-1 text-[12px] text-[var(--text-secondary)]"
                        >
                          <span>{c.label}</span>
                          <span
                            className={
                              c.severity === "ready"
                                ? "text-[var(--status-ready-fg)]"
                                : c.severity === "attention"
                                  ? "text-[var(--status-warn-fg)]"
                                  : "text-[var(--status-err-fg)]"
                            }
                          >
                            {c.detail}
                          </span>
                        </div>
                      ))}
                    </div>
                  ))}
                </div>
              </details>
            )}

            {repairUpdate && (
              <div className="rounded-xl border border-[var(--border-hairline)] bg-[var(--surface-card)] p-3">
                <div className="mb-2 flex items-center justify-between gap-3 text-[13px] font-medium text-[var(--text-primary)]">
                  <span>{repairUpdate.stageLabel}</span>
                  <span className="tabular-mono text-[12px] text-[var(--text-secondary)]">
                    {repairUpdate.metricLabel}
                  </span>
                </div>
                <div className="relative h-1 overflow-hidden rounded-full bg-[var(--slider-track)]">
                  <div
                    className="h-full rounded-full bg-gradient-to-r from-[#ff5a1f] to-[#ff8a4c] transition-[width] duration-300"
                    style={{ width: `${repairUpdate.percent}%` }}
                  />
                </div>
              </div>
            )}

            <div className="flex items-center justify-end gap-2.5 pt-1">
              <motion.button
                type="button"
                disabled={isChecking || isRepairing}
                whileHover={isChecking || isRepairing ? undefined : { scale: 1.015 }}
                whileTap={isChecking || isRepairing ? undefined : { scale: 0.96 }}
                transition={SPRING_CONTROL}
                onClick={() => void onRefresh()}
                style={{ boxShadow: "var(--shadow-card)" }}
                className="inline-flex h-8 items-center justify-center rounded-[9px] border border-[var(--border-hairline)] bg-[var(--surface-card)] px-3 text-[12.5px] font-medium text-[var(--text-primary)] transition-colors hover:border-[var(--border-strong)] hover:bg-[var(--surface-card-hover)] disabled:opacity-50"
              >
                {isChecking ? "Comprobando..." : "Volver a comprobar"}
              </motion.button>
              {health?.canAutoRepair && (
                <motion.button
                  type="button"
                  disabled={isRepairing}
                  whileHover={isRepairing ? undefined : { scale: 1.015 }}
                  whileTap={isRepairing ? undefined : { scale: 0.96 }}
                  transition={SPRING_CONTROL}
                  onClick={() => void onRepair()}
                  className="inline-flex h-8 items-center justify-center rounded-[9px] bg-[#ff5a1f] px-3.5 text-[12.5px] font-semibold text-white transition-[filter] hover:brightness-110 disabled:opacity-50"
                >
                  Reparar automáticamente
                </motion.button>
              )}
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
