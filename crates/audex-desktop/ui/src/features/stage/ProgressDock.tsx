import { motion } from "motion/react";
import { formatDownloadedMib } from "../../lib/format";
import { SPRING_CONTROL, SPRING_STAGE } from "../../lib/motion";
import type { JobProgress } from "../../services/contracts";

interface ProgressDockProps {
  progress: JobProgress;
  cancelling: boolean;
  onCancel: () => void;
}

export function ProgressDock({ progress, cancelling, onCancel }: ProgressDockProps) {
  const hasDownloaded = progress.downloadedBytes > 0;
  const hasPercent = progress.percent !== null;

  return (
    <motion.div
      key="progress-dock"
      data-testid="progress-dock"
      initial={{ opacity: 0, y: 12, scale: 0.97 }}
      animate={{ opacity: 1, y: 0, scale: 1 }}
      exit={{ opacity: 0, y: 12, scale: 0.97, pointerEvents: "none" }}
      transition={SPRING_STAGE}
      style={{ boxShadow: "var(--shadow-dock)" }}
      className="glass-surface flex min-h-[72px] flex-col justify-center rounded-2xl border border-[var(--border-hairline)] bg-[var(--surface-dock)] px-[18px] py-4 backdrop-blur-xl backdrop-saturate-140"
    >
      <div className="mb-2.5 flex items-center justify-between gap-3 text-[13px] font-medium text-[var(--text-primary)]">
        <span>{cancelling ? "Cancelando…" : progress.stageLabel}</span>
        <div className="flex shrink-0 items-center gap-2">
          {hasPercent && (
            <span className="tabular-mono text-[12px] font-semibold text-[var(--text-primary)]">
              {progress.percent}%
            </span>
          )}
          {hasDownloaded && (
            <span className="tabular-mono text-[12px] text-[var(--text-secondary)]">
              {formatDownloadedMib(progress.downloadedBytes)}
            </span>
          )}
        </div>
      </div>

      <div className="flex items-center gap-3">
        <div className="relative h-1 flex-1 overflow-hidden rounded-full bg-[var(--slider-track)]">
          {hasPercent ? (
            <div
              className="h-full rounded-full bg-gradient-to-r from-[#ff5a1f] to-[#ff8a4c] transition-[width] duration-300 ease-[var(--ease-out)]"
              style={{ width: `${Math.max(0, Math.min(100, progress.percent ?? 0))}%` }}
            />
          ) : (
            <div className="progress-indeterminate h-full rounded-full bg-gradient-to-r from-[#ff5a1f] to-[#ff8a4c]" />
          )}
        </div>

        <motion.button
          type="button"
          disabled={cancelling}
          whileTap={cancelling ? undefined : { scale: 0.96 }}
          transition={SPRING_CONTROL}
          onClick={onCancel}
          className="h-7 rounded-lg border border-[var(--border-hairline)] bg-[var(--surface-card)] px-[11px] text-[12px] font-medium text-[var(--text-secondary)] transition-colors hover:bg-[var(--surface-card-hover)] hover:text-[var(--text-primary)] disabled:opacity-50"
        >
          {cancelling ? "Cancelando…" : "Cancelar"}
        </motion.button>
      </div>
    </motion.div>
  );
}
