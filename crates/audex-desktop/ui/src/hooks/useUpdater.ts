import { useCallback, useEffect, useRef, useState } from "react";
import {
  checkForAppUpdate,
  relaunchForUpdate,
  type AudexUpdate,
  type AvailableUpdate,
  type UpdateDownloadProgress,
  type UpdaterErrorKind
} from "../services/updater";

const AUTO_CHECK_DELAY_MS = 2500;
const EMPTY_PROGRESS: UpdateDownloadProgress = {
  downloadedBytes: 0,
  totalBytes: null,
  percent: null
};

type UpdateStatus =
  | "idle"
  | "checking"
  | "upToDate"
  | "available"
  | "downloading"
  | "ready"
  | "restarting"
  | "error";

interface UpdaterState {
  status: UpdateStatus;
  update: AudexUpdate | null;
  progress: UpdateDownloadProgress;
  errorMessage: string | null;
  errorKind: UpdaterErrorKind | null;
}

interface UseUpdaterOptions {
  autoCheck?: boolean;
  audioDownloadActive?: boolean;
  onUpdateAvailable?: (update: AvailableUpdate) => void;
  onUpdateReady?: (update: AvailableUpdate) => void;
}

const INITIAL_STATE: UpdaterState = {
  status: "idle",
  update: null,
  progress: EMPTY_PROGRESS,
  errorMessage: null,
  errorKind: null
};

function readUpdaterError(
  err: unknown,
  fallbackMessage: string,
  fallbackKind: UpdaterErrorKind
): { message: string; kind: UpdaterErrorKind } {
  if (typeof err === "object" && err !== null && "userMessage" in err && "kind" in err) {
    const candidate = err as { userMessage?: unknown; kind?: unknown };
    if (typeof candidate.userMessage === "string" && typeof candidate.kind === "string") {
      return {
        message: candidate.userMessage,
        kind: candidate.kind as UpdaterErrorKind
      };
    }
  }
  return { message: fallbackMessage, kind: fallbackKind };
}

function releasePreviousUpdate(previous: AudexUpdate | null, next: AudexUpdate | null) {
  if (previous && previous !== next) {
    void previous.close?.();
  }
}

export function useUpdater({
  autoCheck = true,
  audioDownloadActive = false,
  onUpdateAvailable,
  onUpdateReady
}: UseUpdaterOptions = {}) {
  const [state, setState] = useState<UpdaterState>(INITIAL_STATE);
  const updateRef = useRef<AudexUpdate | null>(null);
  const readyRef = useRef(false);
  const checkInFlightRef = useRef(false);
  const downloadInFlightRef = useRef(false);
  const restartInFlightRef = useRef(false);
  const hasAttemptedCheckRef = useRef(false);
  const audioDownloadActiveRef = useRef(audioDownloadActive);
  const onUpdateAvailableRef = useRef(onUpdateAvailable);
  const onUpdateReadyRef = useRef(onUpdateReady);
  const mountedRef = useRef(true);

  audioDownloadActiveRef.current = audioDownloadActive;

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      if (updateRef.current && !restartInFlightRef.current) {
        void updateRef.current.close?.();
        updateRef.current = null;
      }
    };
  }, []);

  useEffect(() => {
    onUpdateAvailableRef.current = onUpdateAvailable;
  }, [onUpdateAvailable]);

  useEffect(() => {
    onUpdateReadyRef.current = onUpdateReady;
  }, [onUpdateReady]);

  const performCheck = useCallback(async (silent: boolean) => {
    if (
      checkInFlightRef.current ||
      downloadInFlightRef.current ||
      restartInFlightRef.current ||
      (silent && updateRef.current)
    ) {
      return;
    }

    hasAttemptedCheckRef.current = true;
    checkInFlightRef.current = true;
    if (!silent) {
      readyRef.current = false;
      setState({
        status: "checking",
        update: null,
        progress: EMPTY_PROGRESS,
        errorMessage: null,
        errorKind: null
      });
    }

    try {
      const update = await checkForAppUpdate();
      if (!mountedRef.current) {
        if (update) void update.close?.();
        return;
      }
      if (update) {
        releasePreviousUpdate(updateRef.current, update);
        updateRef.current = update;
        readyRef.current = false;
        setState({
          status: "available",
          update,
          progress: EMPTY_PROGRESS,
          errorMessage: null,
          errorKind: null
        });
        if (silent) onUpdateAvailableRef.current?.(update);
      } else {
        releasePreviousUpdate(updateRef.current, null);
        updateRef.current = null;
        readyRef.current = false;
        if (!silent) {
          setState({
            status: "upToDate",
            update: null,
            progress: EMPTY_PROGRESS,
            errorMessage: null,
            errorKind: null
          });
        }
      }
    } catch (err) {
      if (!silent && mountedRef.current) {
        releasePreviousUpdate(updateRef.current, null);
        updateRef.current = null;
        readyRef.current = false;
        const resolved = readUpdaterError(
          err,
          "No se pudo comprobar la actualización. Inténtalo de nuevo.",
          "checkFailed"
        );
        setState({
          status: "error",
          update: null,
          progress: EMPTY_PROGRESS,
          errorMessage: resolved.message,
          errorKind: resolved.kind
        });
      }
    } finally {
      checkInFlightRef.current = false;
    }
  }, []);

  useEffect(() => {
    if (!autoCheck) return;
    const timer = window.setTimeout(() => {
      if (hasAttemptedCheckRef.current) return;
      void performCheck(true);
    }, AUTO_CHECK_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [autoCheck, performCheck]);

  const checkForUpdates = useCallback(async () => {
    await performCheck(false);
  }, [performCheck]);

  const downloadUpdate = useCallback(async () => {
    const update = updateRef.current;
    if (!update || downloadInFlightRef.current || restartInFlightRef.current) return;

    downloadInFlightRef.current = true;
    readyRef.current = false;
    setState({
      status: "downloading",
      update,
      progress: EMPTY_PROGRESS,
      errorMessage: null,
      errorKind: null
    });

    try {
      await update.download((progress) => {
        if (!mountedRef.current) return;
        setState((current) => ({ ...current, status: "downloading", progress }));
      });
      if (!mountedRef.current) return;
      readyRef.current = true;
      setState((current) => ({
        ...current,
        status: "ready",
        update,
        errorMessage: null,
        errorKind: null
      }));
      onUpdateReadyRef.current?.(update);
    } catch (err) {
      readyRef.current = false;
      if (mountedRef.current) {
        const resolved = readUpdaterError(
          err,
          "No se pudo descargar la actualización. Inténtalo de nuevo.",
          "downloadFailed"
        );
        setState({
          status: "error",
          update,
          progress: EMPTY_PROGRESS,
          errorMessage: resolved.message,
          errorKind: resolved.kind
        });
      }
    } finally {
      downloadInFlightRef.current = false;
    }
  }, []);

  const restartWithUpdate = useCallback(async () => {
    const update = updateRef.current;
    if (
      !update ||
      !readyRef.current ||
      restartInFlightRef.current ||
      audioDownloadActiveRef.current
    ) {
      return;
    }

    restartInFlightRef.current = true;
    setState((current) => ({
      ...current,
      status: "restarting",
      errorMessage: null,
      errorKind: null
    }));
    try {
      await update.install();
      if (!mountedRef.current) return;
      await relaunchForUpdate();
    } catch (err) {
      if (mountedRef.current) {
        const resolved = readUpdaterError(
          err,
          "No se pudo completar la instalación. Inténtalo de nuevo.",
          "installFailed"
        );
        setState((current) => ({
          ...current,
          status: "ready",
          errorMessage: resolved.message,
          errorKind: resolved.kind
        }));
      }
    } finally {
      restartInFlightRef.current = false;
    }
  }, []);

  return {
    ...state,
    checkForUpdates,
    downloadUpdate,
    restartWithUpdate
  };
}

export type UpdaterController = ReturnType<typeof useUpdater>;
