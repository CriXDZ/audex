import { AnimatePresence, motion } from "motion/react";
import type { CSSProperties } from "react";
import {
  PiMusicNoteFill,
  PiPauseFill,
  PiPlayFill,
  PiSkipBackFill,
  PiSkipForwardFill,
  PiSpeakerHighFill,
  PiSpeakerXFill
} from "react-icons/pi";
import { buildTrackSubtitle, formatDuration } from "../../lib/format";
import { SPRING_CONTROL, SPRING_STAGE } from "../../lib/motion";
import type { FolderTrack } from "../../services/contracts";

interface MiniPlayerProps {
  track: FolderTrack;
  currentIndex: number;
  totalTracks: number;
  coverSrc: string | null | undefined;
  isPlaying: boolean;
  currentTime: number;
  duration: number;
  volume: number;
  isMuted: boolean;
  onTogglePlay: () => void;
  onPrevious: () => void;
  onNext: () => void;
  onPreviewSeek: (fraction: number) => void;
  onCommitSeek: (fraction: number) => void;
  onVolumeChange: (volume: number) => void;
  onToggleMute: () => void;
  onOpenQueue: () => void;
}

export function MiniPlayer({
  track,
  currentIndex,
  totalTracks,
  coverSrc,
  isPlaying,
  currentTime,
  duration,
  volume,
  isMuted,
  onTogglePlay,
  onPrevious,
  onNext,
  onPreviewSeek,
  onCommitSeek,
  onVolumeChange,
  onToggleMute,
  onOpenQueue
}: MiniPlayerProps) {
  const effectiveDuration = duration > 0 ? duration : (track.durationSeconds ?? 0);
  const progressFraction =
    effectiveDuration > 0 ? Math.max(0, Math.min(1, currentTime / effectiveDuration)) : 0;
  const effectiveVolume = isMuted ? 0 : volume;
  const mutedVisual = isMuted || volume === 0;

  return (
    <motion.div
      key="mini-player"
      role="region"
      aria-label="Reproductor integrado"
      data-testid="mini-player"
      initial={{ opacity: 0, y: 12, scale: 0.97 }}
      animate={{ opacity: 1, y: 0, scale: 1 }}
      exit={{ opacity: 0, y: 12, scale: 0.97, pointerEvents: "none" }}
      transition={SPRING_STAGE}
      className="relative"
    >
      <motion.div
        aria-hidden="true"
        style={{ background: "var(--halo-player)" }}
        animate={{ opacity: isPlaying ? 0.8 : 0, scale: isPlaying ? 1 : 0.985 }}
        transition={SPRING_STAGE}
        className="pointer-events-none absolute -inset-[2px] -z-10 rounded-[18px] blur-lg"
      />

      <div
        style={{ boxShadow: "var(--shadow-dock)" }}
        className="glass-surface grid min-h-[72px] grid-cols-[minmax(130px,1.1fr)_minmax(210px,1.55fr)_minmax(130px,0.95fr)] items-center gap-3.5 rounded-2xl border border-[var(--border-hairline)] bg-[var(--surface-dock)] px-3.5 py-2.5 backdrop-blur-2xl backdrop-saturate-160 transition-colors duration-200"
      >
        <div className="flex min-w-0 items-center gap-2.5">
          <div className="relative flex h-[38px] w-[38px] shrink-0 items-center justify-center overflow-hidden rounded-[9px] border border-[var(--border-hairline)] bg-[var(--surface-card)] text-[var(--text-tertiary)]">
            <PiMusicNoteFill className="h-[17px] w-[17px]" aria-hidden="true" />
            <AnimatePresence initial={false}>
              {coverSrc && (
                <motion.img
                  key={`${track.id}:${coverSrc}`}
                  src={coverSrc}
                  alt=""
                  initial={{ opacity: 0, scale: 0.96 }}
                  animate={{ opacity: 1, scale: 1 }}
                  exit={{ opacity: 0, scale: 0.96 }}
                  transition={SPRING_STAGE}
                  className="absolute inset-0 block h-full w-full object-cover"
                />
              )}
            </AnimatePresence>
          </div>

          <div className="flex min-w-0 flex-col gap-0.5">
            <strong
              title={track.title}
              className="truncate text-[12.5px] font-semibold leading-tight text-[var(--text-primary)]"
            >
              {track.title}
            </strong>
            <span className="tabular-mono truncate text-[11px] leading-tight text-[var(--text-secondary)]">
              {buildTrackSubtitle(track.artist, track.formatLabel, track.sizeBytes)}
            </span>
          </div>
        </div>

        <div className="flex min-w-0 flex-col items-center gap-[5px]">
          <div className="inline-flex items-center gap-2">
            <motion.button
              type="button"
              aria-label="Anterior"
              title="Anterior"
              disabled={totalTracks <= 1}
              whileHover={totalTracks > 1 ? { scale: 1.06 } : undefined}
              whileTap={totalTracks > 1 ? { scale: 0.94 } : undefined}
              transition={SPRING_CONTROL}
              onClick={onPrevious}
              className="inline-flex h-7 w-7 items-center justify-center rounded-[7px] text-[var(--text-secondary)] transition-colors hover:bg-[var(--surface-card-hover)] hover:text-[var(--text-primary)] disabled:opacity-34"
            >
              <PiSkipBackFill className="h-4 w-4" />
            </motion.button>

            <motion.button
              type="button"
              aria-label={isPlaying ? "Pausar" : "Reproducir"}
              title={isPlaying ? "Pausar" : "Reproducir"}
              whileHover={{ scale: 1.05 }}
              whileTap={{ scale: 0.94 }}
              transition={SPRING_CONTROL}
              onClick={onTogglePlay}
              style={{
                background: "var(--play-btn-bg)",
                color: "var(--play-btn-fg)",
                boxShadow: "var(--play-btn-shadow)"
              }}
              className="inline-flex h-8 w-8 items-center justify-center rounded-full"
            >
              {isPlaying ? (
                <PiPauseFill className="h-[15px] w-[15px]" />
              ) : (
                <PiPlayFill className="h-[15px] w-[15px] translate-x-[0.75px]" />
              )}
            </motion.button>

            <motion.button
              type="button"
              aria-label="Siguiente"
              title="Siguiente"
              disabled={totalTracks <= 1}
              whileHover={totalTracks > 1 ? { scale: 1.06 } : undefined}
              whileTap={totalTracks > 1 ? { scale: 0.94 } : undefined}
              transition={SPRING_CONTROL}
              onClick={onNext}
              className="inline-flex h-7 w-7 items-center justify-center rounded-[7px] text-[var(--text-secondary)] transition-colors hover:bg-[var(--surface-card-hover)] hover:text-[var(--text-primary)] disabled:opacity-34"
            >
              <PiSkipForwardFill className="h-4 w-4" />
            </motion.button>
          </div>

          <div className="slider-group flex min-h-4 w-full items-center gap-2">
            <span className="tabular-mono min-w-[30px] shrink-0 text-center text-[10.5px] leading-none text-[var(--text-tertiary)]">
              {formatDuration(currentTime)}
            </span>
            <input
              type="range"
              min={0}
              max={1000}
              step={1}
              aria-label="Posición de reproducción"
              value={Math.round(progressFraction * 1000)}
              onChange={(e) => {
                const val = Number.parseFloat(e.target.value);
                onPreviewSeek(Number.isFinite(val) ? val / 1000 : 0);
              }}
              onMouseUp={(e) => {
                const val = Number.parseFloat(e.currentTarget.value);
                onCommitSeek(Number.isFinite(val) ? val / 1000 : 0);
              }}
              onTouchEnd={(e) => {
                const val = Number.parseFloat(e.currentTarget.value);
                onCommitSeek(Number.isFinite(val) ? val / 1000 : 0);
              }}
              onKeyUp={(e) => {
                const val = Number.parseFloat(e.currentTarget.value);
                onCommitSeek(Number.isFinite(val) ? val / 1000 : 0);
              }}
              style={
                {
                  "--fill-pct": `${(progressFraction * 100).toFixed(2)}%`
                } as CSSProperties
              }
              className="apple-range min-w-0 flex-1"
            />
            <span className="tabular-mono min-w-[30px] shrink-0 text-center text-[10.5px] leading-none text-[var(--text-tertiary)]">
              {effectiveDuration > 0 ? formatDuration(effectiveDuration) : "0:00"}
            </span>
          </div>
        </div>

        <div className="flex min-w-0 items-center justify-end gap-2">
          <div className="slider-group inline-flex min-h-[26px] min-w-0 items-center gap-1">
            <motion.button
              type="button"
              aria-label={mutedVisual ? "Activar sonido" : "Silenciar"}
              title={mutedVisual ? "Activar sonido" : "Silenciar"}
              whileTap={{ scale: 0.94 }}
              transition={SPRING_CONTROL}
              onClick={onToggleMute}
              className="inline-flex h-[26px] w-[26px] items-center justify-center rounded-[7px] text-[var(--text-secondary)] transition-colors hover:bg-[var(--surface-card-hover)] hover:text-[var(--text-primary)]"
            >
              {mutedVisual ? (
                <PiSpeakerXFill className="h-[15.5px] w-[15.5px]" />
              ) : (
                <PiSpeakerHighFill className="h-[15.5px] w-[15.5px]" />
              )}
            </motion.button>

            <input
              type="range"
              min={0}
              max={1}
              step={0.01}
              aria-label="Volumen"
              value={effectiveVolume}
              onChange={(e) => {
                const val = Number.parseFloat(e.target.value);
                if (Number.isFinite(val)) onVolumeChange(val);
              }}
              style={
                {
                  "--fill-pct": `${(effectiveVolume * 100).toFixed(2)}%`
                } as CSSProperties
              }
              className="apple-range w-[62px] max-[620px]:w-[44px]"
            />
          </div>

          <motion.button
            type="button"
            title="Ver pistas en Descargas"
            whileHover={{ scale: 1.03 }}
            whileTap={{ scale: 0.95 }}
            transition={SPRING_CONTROL}
            onClick={onOpenQueue}
            className="tabular-mono inline-flex h-6 shrink-0 items-center justify-center rounded-[7px] border border-[var(--border-hairline)] bg-[var(--surface-card)] px-2 text-[11px] whitespace-nowrap text-[var(--text-secondary)] transition-colors hover:bg-[var(--surface-card-hover)] hover:text-[var(--text-primary)]"
          >
            {`${currentIndex + 1} / ${totalTracks}`}
          </motion.button>
        </div>
      </div>
    </motion.div>
  );
}
