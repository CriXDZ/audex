import { motion } from "motion/react";
import type { RefObject } from "react";
import { useEffect, useMemo, useState } from "react";
import { HiArrowDownTray, HiMagnifyingGlass, HiXMark } from "react-icons/hi2";
import { shortenFolderLabel } from "../../lib/format";
import { SPRING_CONTROL } from "../../lib/motion";
import type { FolderTrack } from "../../services/contracts";
import { DownloadRow } from "./DownloadRow";

const EAGER_COVER_COUNT = 12;

interface DownloadsViewProps {
  searchInputRef?: RefObject<HTMLInputElement | null>;
  destinationDir: string;
  tracks: FolderTrack[];
  currentTrackId: string | null;
  isPlaying: boolean;
  coverMap: Record<string, string | null>;
  requestCover: (trackId: string) => Promise<string | null>;
  onOpenFolder: () => void;
  onPlayToggle: (trackId: string) => void;
  onDeleteTrack: (trackId: string) => Promise<void>;
}

export function DownloadsView({
  searchInputRef,
  destinationDir,
  tracks,
  currentTrackId,
  isPlaying,
  coverMap,
  requestCover,
  onOpenFolder,
  onPlayToggle,
  onDeleteTrack
}: DownloadsViewProps) {
  const [query, setQuery] = useState("");
  const shortDir = destinationDir ? shortenFolderLabel(destinationDir) : "Descargas";
  const normalizedQuery = query.trim().toLowerCase();

  const filteredTracks = useMemo(() => {
    if (!normalizedQuery) return tracks;
    return tracks.filter((track) => {
      const titleMatch = track.title.toLowerCase().includes(normalizedQuery);
      const artistMatch = (track.artist ?? "").toLowerCase().includes(normalizedQuery);
      return titleMatch || artistMatch;
    });
  }, [tracks, normalizedQuery]);

  useEffect(() => {
    for (const track of tracks.slice(0, EAGER_COVER_COUNT)) {
      if (coverMap[track.id] === undefined) {
        void requestCover(track.id);
      }
    }
  }, [tracks, coverMap, requestCover]);

  return (
    <section
      aria-label="Descargas de la carpeta"
      className="mx-auto flex min-h-0 w-full max-w-[760px] flex-1 flex-col gap-4 overflow-hidden"
    >
      <header className="flex shrink-0 items-center justify-between gap-3 border-b border-[var(--border-hairline)] pb-3">
        <div className="flex min-w-0 items-baseline gap-2.5">
          <h1 className="m-0 text-[18px] font-bold tracking-[-0.02em] text-[var(--text-primary)]">
            Descargas
          </h1>
          <span
            title={destinationDir}
            className="tabular-mono truncate text-[12px] text-[var(--text-tertiary)]"
          >
            {shortDir}
          </span>
        </div>

        <motion.button
          type="button"
          whileHover={{ scale: 1.015 }}
          whileTap={{ scale: 0.96 }}
          transition={SPRING_CONTROL}
          onClick={onOpenFolder}
          style={{ boxShadow: "var(--shadow-card)" }}
          className="inline-flex h-8 shrink-0 items-center justify-center rounded-[9px] border border-[var(--border-hairline)] bg-[var(--surface-card)] px-3 text-[12.5px] font-medium text-[var(--text-primary)] transition-colors hover:border-[var(--border-strong)] hover:bg-[var(--surface-card-hover)]"
        >
          Abrir carpeta
        </motion.button>
      </header>

      <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-hidden">
        {tracks.length > 0 && (
          <div className="flex h-9 shrink-0 items-center gap-2 rounded-[10px] border border-[var(--border-hairline)] bg-[var(--surface-input)] px-3 focus-within:border-[var(--border-strong)] focus-within:bg-[var(--surface-input-focus)]">
            <HiMagnifyingGlass
              aria-hidden="true"
              className="h-4 w-4 shrink-0 text-[var(--text-tertiary)]"
            />
            <input
              ref={searchInputRef}
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Buscar por título o artista…"
              aria-label="Buscar en descargas"
              autoComplete="off"
              spellCheck={false}
              className="h-full min-w-0 flex-1 border-none bg-transparent text-[13px] text-[var(--text-primary)] outline-none placeholder:text-[var(--text-tertiary)]"
            />
            {query.length > 0 && (
              <button
                type="button"
                aria-label="Limpiar búsqueda"
                onClick={() => setQuery("")}
                className="inline-flex h-5 w-5 shrink-0 items-center justify-center rounded-full text-[var(--text-tertiary)] transition-colors hover:bg-[var(--surface-card-hover)] hover:text-[var(--text-primary)]"
              >
                <HiXMark className="h-3.5 w-3.5" />
              </button>
            )}
          </div>
        )}

        {tracks.length === 0 ? (
          <div className="m-auto flex max-w-[380px] flex-col items-center gap-2.5 px-6 py-8 text-center">
            <div
              aria-hidden="true"
              className="mb-1 inline-flex h-12 w-12 items-center justify-center rounded-[14px] border border-[var(--border-hairline)] bg-[var(--surface-card)] text-[var(--text-secondary)]"
            >
              <HiArrowDownTray className="h-[22px] w-[22px]" />
            </div>
            <h2 className="m-0 text-[16px] font-semibold tracking-[-0.015em] text-[var(--text-primary)]">
              Sin pistas en la carpeta
            </h2>
            <p className="mt-0 mb-1.5 text-[13px] leading-relaxed text-[var(--text-secondary)]">
              Las pistas que descargues o tengas en esta carpeta aparecerán aquí con reproducción inmediata.
            </p>
            <motion.button
              type="button"
              whileHover={{ scale: 1.015 }}
              whileTap={{ scale: 0.96 }}
              transition={SPRING_CONTROL}
              onClick={onOpenFolder}
              style={{ boxShadow: "var(--shadow-card)" }}
              className="inline-flex h-8 items-center justify-center rounded-[9px] border border-[var(--border-hairline)] bg-[var(--surface-card)] px-3 text-[12.5px] font-medium text-[var(--text-primary)] transition-colors hover:border-[var(--border-strong)] hover:bg-[var(--surface-card-hover)]"
            >
              Abrir carpeta destino
            </motion.button>
          </div>
        ) : filteredTracks.length === 0 ? (
          <div className="m-auto flex max-w-[360px] flex-col items-center gap-2 px-6 py-8 text-center">
            <h2 className="m-0 text-[15px] font-semibold text-[var(--text-primary)]">
              Sin coincidencias
            </h2>
            <p className="mt-0 mb-1 text-[13px] text-[var(--text-secondary)]">
              No se encontraron pistas que coincidan con «{query.trim()}».
            </p>
            <motion.button
              type="button"
              whileHover={{ scale: 1.015 }}
              whileTap={{ scale: 0.96 }}
              transition={SPRING_CONTROL}
              onClick={() => setQuery("")}
              style={{ boxShadow: "var(--shadow-card)" }}
              className="inline-flex h-8 items-center justify-center rounded-[9px] border border-[var(--border-hairline)] bg-[var(--surface-card)] px-3 text-[12.5px] font-medium text-[var(--text-primary)] transition-colors hover:border-[var(--border-strong)] hover:bg-[var(--surface-card-hover)]"
            >
              Limpiar búsqueda
            </motion.button>
          </div>
        ) : (
          <div
            role="list"
            className="thin-scrollbar flex min-h-0 flex-1 flex-col divide-y divide-[var(--border-subtle)] overflow-y-auto rounded-[14px] border border-[var(--border-hairline)] bg-[var(--surface-card)]"
          >
            {filteredTracks.map((track, idx) => (
              <DownloadRow
                key={track.id}
                track={track}
                isCurrent={currentTrackId === track.id}
                isPlaying={isPlaying}
                cachedCover={coverMap[track.id]}
                eagerCover={idx < EAGER_COVER_COUNT}
                requestCover={requestCover}
                onPlayToggle={onPlayToggle}
                onDelete={onDeleteTrack}
              />
            ))}
          </div>
        )}
      </div>
    </section>
  );
}
