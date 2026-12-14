import { AnimatePresence, motion } from "motion/react";
import type { RefObject } from "react";
import { SPRING_STAGE } from "../../lib/motion";
import type {
  ActiveTab,
  AudioFormat,
  FolderTrack,
  InspectedTrack,
  JobProgress,
  SourceKind,
  UserFacingError
} from "../../services/contracts";
import { DownloadsView } from "../downloads/DownloadsView";
import { SourceInput } from "./SourceInput";
import { StageDock } from "./StageDock";
import { TrackPreview } from "./TrackPreview";
import { WelcomeState } from "./WelcomeState";

interface StageProps {
  sourceInputRef?: RefObject<HTMLInputElement | null>;
  downloadsSearchRef?: RefObject<HTMLInputElement | null>;
  activeTab: ActiveTab;
  sourceKind: SourceKind;
  inputValue: string;
  inspectedTrack: InspectedTrack | null;
  canDirectCopy: boolean;
  outputFormat: AudioFormat;
  isInspecting: boolean;
  isRunning: boolean;
  isCancelling: boolean;
  isDraggingFile: boolean;
  progress: JobProgress;
  error: UserFacingError | null;
  destinationDir: string;
  folderTracks: FolderTrack[];
  coverMap: Record<string, string | null>;
  currentTrack: FolderTrack | null;
  currentIndex: number;
  isPlaying: boolean;
  currentTime: number;
  duration: number;
  volume: number;
  isMuted: boolean;
  onInputChange: (val: string) => void;
  onInspect: () => void;
  onPickFile: () => void;
  onResolvedCover: (url: string | null) => void;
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
  onToggleQueueTab: () => void;
  onOpenFolder: () => void;
  onPlayFolderTrack: (trackId: string) => void;
  onDeleteFolderTrack: (trackId: string) => Promise<void>;
  requestCover: (trackId: string) => Promise<string | null>;
}

export function Stage(props: StageProps) {
  const currentCoverSrc = props.currentTrack ? props.coverMap[props.currentTrack.id] : undefined;

  return (
    <main
      aria-label="Escenario principal"
      className="relative z-1 flex min-h-0 flex-col gap-[18px] overflow-hidden px-8 pt-[22px] pb-6"
    >
      <div className="grid min-h-0 flex-1 grid-rows-[minmax(0,1fr)] overflow-hidden [&>*]:col-start-1 [&>*]:row-start-1">
        <AnimatePresence initial={false}>
          {props.activeTab === "downloads" ? (
            <motion.div
              key="stage-downloads"
              initial={{ opacity: 0, y: 8, scale: 0.985 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={{ opacity: 0, y: -6, scale: 0.985, pointerEvents: "none" }}
              transition={SPRING_STAGE}
              className="flex h-full min-h-0 w-full flex-col overflow-hidden"
            >
              <DownloadsView
                searchInputRef={props.downloadsSearchRef}
                destinationDir={props.destinationDir}
                tracks={props.folderTracks}
                currentTrackId={props.currentTrack?.id ?? null}
                isPlaying={props.isPlaying}
                coverMap={props.coverMap}
                requestCover={props.requestCover}
                onOpenFolder={props.onOpenFolder}
                onPlayToggle={props.onPlayFolderTrack}
                onDeleteTrack={props.onDeleteFolderTrack}
              />
            </motion.div>
          ) : (
            <motion.div
              key="stage-capture"
              initial={{ opacity: 0, y: 8, scale: 0.985 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={{ opacity: 0, y: -6, scale: 0.985, pointerEvents: "none" }}
              transition={SPRING_STAGE}
              className="flex h-full min-h-0 w-full flex-col gap-[18px] overflow-hidden"
            >
              <SourceInput
                inputRef={props.sourceInputRef}
                sourceKind={props.sourceKind}
                value={props.inputValue}
                disabled={props.isRunning}
                isInspecting={props.isInspecting}
                isDraggingFile={props.isDraggingFile}
                onChange={props.onInputChange}
                onInspect={props.onInspect}
                onPickFile={props.onPickFile}
              />

              <div className="grid min-h-0 flex-1 place-items-center overflow-hidden [&>*]:col-start-1 [&>*]:row-start-1">
                <AnimatePresence initial={false}>
                  {props.inspectedTrack ? (
                    <TrackPreview
                      key={props.inspectedTrack.canDirectCopyCheckKey}
                      track={props.inspectedTrack}
                      canDirectCopy={props.canDirectCopy}
                      outputFormat={props.outputFormat}
                      onResolvedCover={props.onResolvedCover}
                    />
                  ) : (
                    <WelcomeState key="welcome-state" isDraggingFile={props.isDraggingFile} />
                  )}
                </AnimatePresence>
              </div>
            </motion.div>
          )}
        </AnimatePresence>
      </div>

      <StageDock
        isRunning={props.isRunning}
        progress={props.progress}
        isCancelling={props.isCancelling}
        error={props.error}
        currentTrack={props.currentTrack}
        currentIndex={props.currentIndex}
        totalTracks={props.folderTracks.length}
        currentCoverSrc={currentCoverSrc}
        isPlaying={props.isPlaying}
        currentTime={props.currentTime}
        duration={props.duration}
        volume={props.volume}
        isMuted={props.isMuted}
        onCancelJob={props.onCancelJob}
        onDismissError={props.onDismissError}
        onPickDestination={props.onPickDestination}
        onTogglePlay={props.onTogglePlay}
        onPrevious={props.onPrevious}
        onNext={props.onNext}
        onPreviewSeek={props.onPreviewSeek}
        onCommitSeek={props.onCommitSeek}
        onVolumeChange={props.onVolumeChange}
        onToggleMute={props.onToggleMute}
        onOpenQueue={props.onToggleQueueTab}
      />
    </main>
  );
}
