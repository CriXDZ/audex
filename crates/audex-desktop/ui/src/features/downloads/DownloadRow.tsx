import { motion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { PiPauseFill, PiPlayFill, PiTrashBold } from "react-icons/pi";
import { ConfirmPopover } from "../../components/ui/ConfirmPopover";
import { buildTrackSubtitle } from "../../lib/format";
import { SPRING_CONTROL } from "../../lib/motion";
import type { FolderTrack } from "../../services/contracts";
import { LazyCover } from "./LazyCover";

interface DownloadRowProps {
  track: FolderTrack;
  isCurrent: boolean;
  isPlaying: boolean;
  cachedCover: string | null | undefined;
  eagerCover?: boolean;
  requestCover: (trackId: string) => Promise<string | null>;
  onPlayToggle: (trackId: string) => void;
  onDelete: (trackId: string) => Promise<void>;
}

export function DownloadRow({
  track,
  isCurrent,
  isPlaying,
  cachedCover,
  eagerCover = false,
  requestCover,
  onPlayToggle,
  onDelete
}: DownloadRowProps) {
  const [confirmOpen, setConfirmOpen] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const rowRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (isCurrent && typeof rowRef.current?.scrollIntoView === "function") {
      rowRef.current.scrollIntoView({ block: "nearest", behavior: "smooth" });
    }
  }, [isCurrent]);

  const rowPlaying = isCurrent && isPlaying;
  const playLabel = rowPlaying ? "Pausar" : "Reproducir";

  const handleConfirmDelete = async () => {
    setDeleting(true);
    try {
      await onDelete(track.id);
      setConfirmOpen(false);
    } finally {
      setDeleting(false);
    }
  };

  return (
    <div
      ref={rowRef}
      role="listitem"
      data-active={isCurrent ? "true" : "false"}
      className={`flex items-center gap-[13px] px-3.5 py-2.5 transition-colors duration-150 ${
        isCurrent
          ? "bg-[var(--surface-card-active)]"
          : "hover:bg-[var(--surface-card-hover)]"
      }`}
    >
      <LazyCover
        trackId={track.id}
        cachedSrc={cachedCover}
        eager={eagerCover}
        requestCover={requestCover}
      />

      <div className="flex min-w-0 flex-1 flex-col gap-[3px]">
        <strong
          title={track.title}
          className={`truncate text-[13px] font-semibold ${
            isCurrent ? "text-[var(--accent-text)]" : "text-[var(--text-primary)]"
          }`}
        >
          {track.title}
        </strong>
        <span className="tabular-mono truncate text-[12px] leading-[1.3] text-[var(--text-secondary)]">
          {buildTrackSubtitle(track.artist, track.formatLabel, track.sizeBytes)}
        </span>
      </div>

      <div className="relative flex shrink-0 items-center gap-1.5">
        <motion.button
          type="button"
          title={playLabel}
          aria-label={`${playLabel} ${track.title}`}
          whileHover={{ scale: 1.04 }}
          whileTap={{ scale: 0.94 }}
          transition={SPRING_CONTROL}
          onClick={() => onPlayToggle(track.id)}
          style={{ boxShadow: "var(--shadow-card)" }}
          className={`inline-flex h-[34px] w-[34px] shrink-0 items-center justify-center rounded-[9px] border transition-colors ${
            rowPlaying
              ? "border-[var(--border-strong)] bg-[var(--surface-card-active)] text-[var(--text-primary)]"
              : "border-[var(--border-hairline)] bg-[var(--surface-card)] text-[var(--text-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--text-primary)]"
          }`}
        >
          {rowPlaying ? (
            <PiPauseFill className="h-[15px] w-[15px]" />
          ) : (
            <PiPlayFill className="h-[15px] w-[15px] translate-x-[0.5px]" />
          )}
        </motion.button>

        <motion.button
          type="button"
          title="Eliminar pista"
          aria-label={`Eliminar ${track.title}`}
          aria-expanded={confirmOpen}
          whileHover={{ scale: 1.04 }}
          whileTap={{ scale: 0.94 }}
          transition={SPRING_CONTROL}
          onClick={() => setConfirmOpen((prev) => !prev)}
          style={{ boxShadow: "var(--shadow-card)" }}
          className="inline-flex h-[34px] w-[34px] shrink-0 items-center justify-center rounded-[9px] border border-[var(--border-hairline)] bg-[var(--surface-card)] text-[var(--text-secondary)] transition-colors hover:border-[#ff453a]/40 hover:text-[var(--status-err-fg)]"
        >
          <PiTrashBold className="h-[15.5px] w-[15.5px]" />
        </motion.button>

        <ConfirmPopover
          open={confirmOpen}
          title="Mover a la papelera"
          description={`¿Enviar "${track.title}" a la papelera de reciclaje?`}
          confirmLabel="Mover a la papelera"
          busy={deleting}
          onConfirm={() => void handleConfirmDelete()}
          onCancel={() => setConfirmOpen(false)}
        />
      </div>
    </div>
  );
}
