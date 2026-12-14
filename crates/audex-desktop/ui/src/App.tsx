import { MotionConfig } from "motion/react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { ToastBanner } from "./components/ui/ToastBanner";
import { Inspector } from "./features/inspector/Inspector";
import { Stage } from "./features/stage/Stage";
import { AboutModal } from "./features/titlebar/AboutModal";
import { EngineStatusModal } from "./features/titlebar/EngineStatusModal";
import { Titlebar } from "./features/titlebar/Titlebar";
import { useAudioPlayer } from "./hooks/useAudioPlayer";
import { useDownloadsFolder } from "./hooks/useDownloadsFolder";
import { useDownloadSession } from "./hooks/useDownloadSession";
import { useEngineHealth } from "./hooks/useEngineHealth";
import { useExportSettings } from "./hooks/useExportSettings";
import { useTheme } from "./hooks/useTheme";
import { useToast } from "./hooks/useToast";
import { useUpdater } from "./hooks/useUpdater";
import { audexClient } from "./services/audexClient";
import type { CompletedTrack } from "./services/contracts";
import type { AvailableUpdate } from "./services/updater";

export function App() {
  const [ambientCoverSrc, setAmbientCoverSrc] = useState<string | null>(null);
  const [isAboutOpen, setIsAboutOpen] = useState(false);
  const isAboutOpenRef = useRef(false);
  isAboutOpenRef.current = isAboutOpen;
  const sourceInputRef = useRef<HTMLInputElement | null>(null);
  const downloadsSearchRef = useRef<HTMLInputElement | null>(null);
  const windowActions = useMemo(() => audexClient.getWindowActions(), []);
  const toastApi = useToast();
  const { theme, toggleTheme } = useTheme();
  const exportSettings = useExportSettings();
  const folder = useDownloadsFolder(
    exportSettings.settings.destinationDir,
    exportSettings.destinationReady
  );
  const player = useAudioPlayer(folder.tracks, folder.requestCover);
  const engineHealth = useEngineHealth(
    exportSettings.settings.destinationDir,
    exportSettings.destinationReady
  );

  const openAboutModal = useCallback(() => {
    engineHealth.closeModal();
    setIsAboutOpen(true);
  }, [engineHealth]);
  const closeAboutModal = useCallback(() => setIsAboutOpen(false), []);

  const handleDownloadCompleted = useCallback(
    async (completed: CompletedTrack) => {
      folder.seedCompletedTrack(completed);
      await folder.refresh();
      player.selectTrackPaused(completed.trackId);
      toastApi.show(completed);
    },
    [folder, player, toastApi]
  );

  const session = useDownloadSession(exportSettings.settings, {
    onCompleted: handleDownloadCompleted
  });

  const handleUpdateAvailable = useCallback(
    (update: AvailableUpdate) => {
      toastApi.showUpdate(update);
    },
    [toastApi]
  );
  const handleUpdateReady = useCallback(
    (update: AvailableUpdate) => {
      if (!isAboutOpenRef.current) {
        toastApi.showUpdateReady(update);
      }
    },
    [toastApi]
  );
  const updater = useUpdater({
    audioDownloadActive: session.isRunning,
    onUpdateAvailable: handleUpdateAvailable,
    onUpdateReady: handleUpdateReady
  });
  const handleReviewUpdate = useCallback(() => {
    toastApi.dismiss();
    openAboutModal();
  }, [openAboutModal, toastApi]);
  const handleRestartUpdate = useCallback(() => {
    if (session.isRunning) return;
    toastApi.dismiss();
    void updater.restartWithUpdate();
  }, [session.isRunning, toastApi, updater]);

  useEffect(() => {
    if (!session.inspectedTrack) {
      setAmbientCoverSrc(null);
    }
  }, [session.inspectedTrack]);

  useEffect(() => {
    const isInteractiveElement = (el: Element | null): boolean => {
      if (!el) return false;
      const tag = el.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || tag === "BUTTON" || tag === "A") {
        return true;
      }
      return el instanceof HTMLElement && el.isContentEditable;
    };

    const handleGlobalKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !engineHealth.isOpen && !isAboutOpen && toastApi.toast) {
        toastApi.dismiss();
        return;
      }

      if (engineHealth.isOpen || isAboutOpen) return;

      const mod = e.ctrlKey || e.metaKey;
      const lowerKey = e.key.toLowerCase();

      if (mod && (lowerKey === "l" || lowerKey === "k")) {
        e.preventDefault();
        if (session.activeTab === "downloads") {
          downloadsSearchRef.current?.focus();
          downloadsSearchRef.current?.select();
        } else {
          if (session.activeTab === "localFile" && !session.isRunning) {
            session.switchTab("url");
          }
          requestAnimationFrame(() => {
            sourceInputRef.current?.focus();
            sourceInputRef.current?.select();
          });
        }
        return;
      }

      if (mod && lowerKey === "o") {
        if (session.activeTab === "localFile" && !session.isRunning) {
          e.preventDefault();
          void session.pickLocalFile();
        }
        return;
      }

      if ((e.code === "Space" || e.key === " ") && !mod && !e.altKey) {
        if (isInteractiveElement(document.activeElement)) return;
        if (!session.isRunning && player.currentTrack) {
          e.preventDefault();
          player.togglePlay();
        }
      }
    };

    window.addEventListener("keydown", handleGlobalKeyDown);
    return () => window.removeEventListener("keydown", handleGlobalKeyDown);
  }, [engineHealth.isOpen, isAboutOpen, player, session, toastApi]);

  const handleToggleQueueTab = useCallback(() => {
    if (session.isRunning) return;
    if (session.activeTab === "downloads") {
      session.switchTab(session.sourceKind);
    } else {
      session.switchTab("downloads");
    }
  }, [session]);

  return (
    <MotionConfig reducedMotion="user">
      <div
        className="grid h-screen w-screen grid-rows-[46px_minmax(0,1fr)] overflow-hidden transition-colors duration-200"
        style={{ background: "var(--bg-canvas-gradient)" }}
      >
        <Titlebar
          activeTab={session.activeTab}
          downloadsCount={folder.tracks.length}
          disabled={session.isRunning}
          theme={theme}
          onToggleTheme={toggleTheme}
          healthSeverity={
            engineHealth.isChecking && !engineHealth.health
              ? "checking"
              : (engineHealth.health?.severity ?? "missing")
          }
          healthTooltip={
            engineHealth.health?.statusTooltip ?? "Estado del motor: Comprobando..."
          }
          windowActions={windowActions}
          onSelectTab={session.switchTab}
          onOpenHealthModal={() => {
            closeAboutModal();
            void engineHealth.openModal();
          }}
          onOpenAboutModal={openAboutModal}
        />

        <div className="relative grid min-h-0 grid-cols-[minmax(0,1fr)_clamp(370px,32vw,400px)] overflow-hidden">
          <div
            aria-hidden="true"
            className={`pointer-events-none absolute inset-0 z-0 overflow-hidden ${
              session.isRunning ? "animate-[pulse_3.6s_ease-in-out_infinite]" : ""
            }`}
          >
            {ambientCoverSrc && (
              <img
                src={ambientCoverSrc}
                alt=""
                style={{ opacity: "var(--ambient-cover-opacity)" }}
                className="absolute -inset-[15%] h-[130%] w-[130%] scale-[1.06] object-cover blur-[100px] saturate-160 transition-opacity duration-600"
              />
            )}
            <div
              className="absolute inset-0"
              style={{ background: "var(--bg-stage-vignette)" }}
            />
          </div>

          <Stage
            sourceInputRef={sourceInputRef}
            downloadsSearchRef={downloadsSearchRef}
            activeTab={session.activeTab}
            sourceKind={session.sourceKind}
            inputValue={session.inputValue}
            inspectedTrack={session.inspectedTrack}
            canDirectCopy={session.canDirectCopy}
            outputFormat={exportSettings.settings.format}
            isInspecting={session.isInspecting}
            isRunning={session.isRunning}
            isCancelling={session.isCancelling}
            isDraggingFile={session.isDraggingFile}
            progress={session.progress}
            error={session.error}
            destinationDir={exportSettings.settings.destinationDir}
            folderTracks={folder.tracks}
            coverMap={folder.coverMap}
            currentTrack={player.currentTrack}
            currentIndex={player.currentIndex}
            isPlaying={player.isPlaying}
            currentTime={player.currentTime}
            duration={player.duration}
            volume={player.volume}
            isMuted={player.isMuted}
            onInputChange={(val) => {
              toastApi.dismiss();
              session.setInputValue(val);
            }}
            onInspect={() => {
              toastApi.dismiss();
              void session.inspect();
            }}
            onPickFile={() => {
              toastApi.dismiss();
              void session.pickLocalFile();
            }}
            onResolvedCover={setAmbientCoverSrc}
            onCancelJob={() => void session.cancel()}
            onDismissError={session.dismissError}
            onPickDestination={() => void exportSettings.chooseDestination()}
            onTogglePlay={player.togglePlay}
            onPrevious={player.previous}
            onNext={player.next}
            onPreviewSeek={player.previewSeek}
            onCommitSeek={player.commitSeek}
            onVolumeChange={player.setVolume}
            onToggleMute={player.toggleMute}
            onToggleQueueTab={handleToggleQueueTab}
            onOpenFolder={() => void folder.openFolder()}
            onPlayFolderTrack={player.playTrackById}
            onDeleteFolderTrack={folder.deleteTrack}
            requestCover={folder.requestCover}
          />

          <Inspector
            settings={exportSettings.settings}
            sourceKind={session.sourceKind}
            dimmed={session.activeTab === "downloads"}
            locked={session.isRunning}
            onFormatChange={exportSettings.setFormat}
            onQualityChange={exportSettings.setQuality}
            onManualBitrateChange={exportSettings.setManualBitrate}
            onVolumeChange={exportSettings.setVolume}
            onCustomLoudnessApply={exportSettings.setCustomLoudness}
            onCheckQualityChange={exportSettings.setCheckQualityAfter}
            onSplitChaptersChange={exportSettings.setSplitChapters}
            onPickDestination={() => void exportSettings.chooseDestination()}
            onStartExport={() => {
              toastApi.dismiss();
              void session.start();
            }}
          />
        </div>

        <audio ref={player.audioRef} preload="metadata" className="hidden" {...player.audioProps} />

        <ToastBanner
          toast={toastApi.toast}
          audioDownloadActive={session.isRunning}
          onOpen={(trackId) => void folder.revealTrack(trackId)}
          onReviewUpdate={handleReviewUpdate}
          onRestartUpdate={handleRestartUpdate}
          onDismiss={toastApi.dismiss}
          onPause={toastApi.pause}
          onResume={toastApi.resume}
        />

        <AboutModal
          open={isAboutOpen}
          onClose={closeAboutModal}
          updater={updater}
          audioDownloadActive={session.isRunning}
        />

        <EngineStatusModal
          open={engineHealth.isOpen}
          health={engineHealth.health}
          isChecking={engineHealth.isChecking}
          isRepairing={engineHealth.isRepairing}
          repairUpdate={engineHealth.repairUpdate}
          onClose={engineHealth.closeModal}
          onRefresh={engineHealth.refresh}
          onRepair={engineHealth.repair}
        />
      </div>
    </MotionConfig>
  );
}
