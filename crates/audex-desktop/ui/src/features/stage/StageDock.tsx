import { AnimatePresence } from "motion/react";
import type { FolderTrack, JobProgress, UserFacingError } from "../../services/contracts";
import { ErrorNotice } from "./ErrorNotice";
import { MiniPlayer } from "./MiniPlayer";
import { ProgressDock } from "./ProgressDock";

interface StageDockProps {
  isRunning: boolean;
  progress: JobProgress;
  isCancelling: boolean;
  error: UserFacingError | null;
  currentTrack: FolderTrack | null;
  currentIndex: number;
  totalTracks: number;
  currentCoverSrc: string | null | undefined;
  isPlaying: boolean;
  currentTime: number;
  duration: number;
  volume: number;
  isMuted: boolean;
  onCancelJob: () => void;
  onDismissError: () => void;
  onPickDestination?: () => void;
  onTogglePlay: () => void;
  onPrevious: () => void;
  onNext: () => void;
  onPreviewSeek: (fraction: number) => void;
  onCommitSeek: (fraction: number) => void;
  onVolumeChange: (volume: number) => void;
  onToggleMute: () => void;
  onOpenQueue: () => void;
}

export function StageDock({
  isRunning,
  progress,
  isCancelling,
  error,
  currentTrack,
  currentIndex,
  totalTracks,
  currentCoverSrc,
  isPlaying,
  currentTime,
  duration,
  volume,
  isMuted,
  onCancelJob,
  onDismissError,
  onPickDestination,
  onTogglePlay,
  onPrevious,
  onNext,
  onPreviewSeek,
  onCommitSeek,
  onVolumeChange,
  onToggleMute,
  onOpenQueue
}: StageDockProps) {
  const showProgress = isRunning;
  const showError = !isRunning && error !== null;
  const showPlayer = !isRunning && error === null && currentTrack !== null && currentIndex >= 0;
  const hasContent = showProgress || showError || showPlayer;

  if (!hasContent) {
    return null;
  }

  return (
    <div className="mx-auto grid min-h-[76px] w-full max-w-[760px] shrink-0 items-end [&>*]:col-start-1 [&>*]:row-start-1">
      <AnimatePresence initial={false}>
        {showProgress && (
          <ProgressDock
            key="progress-dock"
            progress={progress}
            cancelling={isCancelling}
            onCancel={onCancelJob}
          />
        )}

        {showError && error && (
          <ErrorNotice
            key="error-notice"
            error={error}
            onDismiss={onDismissError}
            onPickDestination={onPickDestination}
          />
        )}

        {showPlayer && currentTrack && (
          <MiniPlayer
            key="mini-player"
            track={currentTrack}
            currentIndex={currentIndex}
            totalTracks={totalTracks}
            coverSrc={currentCoverSrc}
            isPlaying={isPlaying}
            currentTime={currentTime}
            duration={duration}
            volume={volume}
            isMuted={isMuted}
            onTogglePlay={onTogglePlay}
            onPrevious={onPrevious}
            onNext={onNext}
            onPreviewSeek={onPreviewSeek}
            onCommitSeek={onCommitSeek}
            onVolumeChange={onVolumeChange}
            onToggleMute={onToggleMute}
            onOpenQueue={onOpenQueue}
          />
        )}
      </AnimatePresence>
    </div>
  );
}
