import { motion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { PiLightningFill, PiMusicNoteFill } from "react-icons/pi";
import { formatDuration } from "../../lib/format";
import { SPRING_STAGE } from "../../lib/motion";
import type { AudioFormat, InspectedTrack } from "../../services/contracts";

interface TrackPreviewProps {
  track: InspectedTrack;
  canDirectCopy: boolean;
  outputFormat: AudioFormat;
  onResolvedCover: (url: string | null) => void;
}

export function TrackPreview({
  track,
  canDirectCopy,
  outputFormat,
  onResolvedCover
}: TrackPreviewProps) {
  const [candidateIndex, setCandidateIndex] = useState(0);
  const [coverLoaded, setCoverLoaded] = useState(false);
  const imgRef = useRef<HTMLImageElement | null>(null);

  const candidateKey = track.coverCandidates.join("|");
  useEffect(() => {
    setCandidateIndex(0);
    const first = track.coverCandidates[0] ?? null;
    if (!first) {
      setCoverLoaded(false);
      onResolvedCover(null);
    } else if (first.startsWith("data:image/")) {
      setCoverLoaded(true);
      onResolvedCover(first);
    } else {
      setCoverLoaded(false);
    }
  }, [candidateKey, track.coverCandidates, onResolvedCover]);

  const activeSrc = track.coverCandidates[candidateIndex] ?? null;

  useEffect(() => {
    if (!activeSrc) return;
    if (activeSrc.startsWith("data:image/")) {
      setCoverLoaded(true);
      onResolvedCover(activeSrc);
      return;
    }
    const el = imgRef.current;
    if (el && el.complete && el.naturalWidth > 0) {
      setCoverLoaded(true);
      onResolvedCover(activeSrc);
    }
  }, [activeSrc, onResolvedCover]);
  const showLossyWarning =
    track.alreadyCompressed && (outputFormat === "Flac" || outputFormat === "Wav");

  return (
    <motion.article
      initial={{ opacity: 0, y: 8, scale: 0.97 }}
      animate={{ opacity: 1, y: 0, scale: 1 }}
      exit={{ opacity: 0, y: -6, scale: 0.97, pointerEvents: "none" }}
      transition={SPRING_STAGE}
      className="grid w-full max-w-[760px] grid-cols-[auto_minmax(0,1fr)] items-center gap-x-9 gap-y-[18px] max-[640px]:grid-cols-1 max-[640px]:justify-items-center max-[640px]:text-center"
    >
      <div className="relative">
        {coverLoaded && activeSrc ? (
          <img
            src={activeSrc}
            alt=""
            aria-hidden="true"
            className="pointer-events-none absolute -inset-5 -z-10 h-[calc(100%+40px)] w-[calc(100%+40px)] rounded-[28px] object-cover opacity-35 blur-2xl saturate-150 transition-opacity duration-300"
          />
        ) : (
          <div
            aria-hidden="true"
            style={{ background: "var(--halo-ambient)" }}
            className="pointer-events-none absolute -inset-5 -z-10 rounded-[28px] opacity-75 blur-2xl"
          />
        )}

        <div
          style={{ boxShadow: "var(--shadow-cover)" }}
          className="relative aspect-square w-[clamp(168px,min(22vw,32vh),248px)] overflow-hidden rounded-[18px] bg-[var(--surface-card)]"
        >
          {!coverLoaded && (
            <div
              aria-hidden="true"
              className="flex h-full w-full items-center justify-center bg-[var(--surface-card)] text-[var(--text-tertiary)]"
            >
              <PiMusicNoteFill className="h-11 w-11" />
            </div>
          )}

          {activeSrc && (
            <img
              ref={imgRef}
              src={activeSrc}
              alt="Portada de la pista"
              onLoad={() => {
                setCoverLoaded(true);
                onResolvedCover(activeSrc);
              }}
              onError={() => {
                setCoverLoaded(false);
                if (candidateIndex + 1 < track.coverCandidates.length) {
                  setCandidateIndex((i) => i + 1);
                } else {
                  onResolvedCover(null);
                }
              }}
              className={`absolute inset-0 block h-full w-full object-cover transition-opacity duration-200 ${
                coverLoaded ? "opacity-100" : "opacity-0"
              }`}
            />
          )}

          <div
            aria-hidden="true"
            className="pointer-events-none absolute inset-0 rounded-[18px] shadow-[inset_0_1px_0_rgba(255,255,255,0.16)]"
          />
        </div>
      </div>

      <div className="flex min-w-0 flex-col items-start gap-2.5 max-[640px]:items-center">
        <h2
          title={track.title}
          className="m-0 line-clamp-2 text-[clamp(22px,2.4vw,30px)] font-bold leading-[1.12] tracking-[-0.03em] text-[var(--text-primary)]"
        >
          {track.title}
        </h2>
        <p className="m-0 max-w-full truncate text-[15px] font-medium text-[var(--text-artist)]">
          {track.artist}
        </p>

        <div className="mt-1.5 flex flex-wrap items-center gap-2 max-[640px]:justify-center">
          <span className="tabular-mono inline-flex h-[26px] items-center whitespace-nowrap rounded-full border border-[var(--border-hairline)] bg-[var(--surface-chip)] px-[11px] text-[12px] text-[var(--text-primary)] backdrop-blur-md">
            {formatDuration(track.durationSeconds)}
          </span>
          <span className="tabular-mono inline-flex h-[26px] items-center whitespace-nowrap rounded-full border border-[var(--border-hairline)] bg-[var(--surface-chip)] px-[11px] text-[12px] text-[var(--text-primary)] backdrop-blur-md">
            {track.specsSummary}
          </span>
          {track.chaptersCount > 0 && (
            <span className="inline-flex h-[26px] items-center whitespace-nowrap rounded-full border border-[var(--border-hairline)] bg-[var(--surface-chip)] px-[11px] text-[12px] text-[var(--text-primary)] backdrop-blur-md">
              {track.chaptersCount} capítulos
            </span>
          )}
          {canDirectCopy && (
            <span
              title="Copia directa sin pérdida"
              className="inline-flex h-[26px] items-center gap-[5px] whitespace-nowrap rounded-full border border-[var(--border-hairline)] bg-[var(--surface-chip)] px-2.5 text-[12px] font-medium text-[var(--text-secondary)] backdrop-blur-md"
            >
              <PiLightningFill aria-hidden="true" className="h-3 w-3 shrink-0" />
              <span>Directo</span>
            </span>
          )}
        </div>
      </div>

      {showLossyWarning && (
        <div
          role="status"
          className="col-span-full rounded-xl border border-[#ffd60a]/28 bg-[var(--status-warn-bg)] px-3.5 py-2.5 text-[12.5px] text-[var(--status-warn-fg)]"
        >
          El audio original ya está comprimido; guardarlo en FLAC o WAV no recuperará detalle perdido.
        </div>
      )}
    </motion.article>
  );
}
