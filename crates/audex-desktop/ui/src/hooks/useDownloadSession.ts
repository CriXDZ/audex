import { useCallback, useEffect, useRef, useState } from "react";
import { audexClient } from "../services/audexClient";
import type {
  ActiveTab,
  CompletedTrack,
  ExportSettings,
  InspectedTrack,
  JobProgress,
  SourceKind,
  UserFacingError
} from "../services/contracts";

interface SessionCallbacks {
  onCompleted: (track: CompletedTrack) => Promise<void> | void;
}

export function useDownloadSession(
  settings: ExportSettings,
  callbacks: SessionCallbacks
) {
  const [activeTab, setActiveTabState] = useState<ActiveTab>("url");
  const [sourceKind, setSourceKind] = useState<SourceKind>("url");
  const [inputValue, setInputValueState] = useState("");
  const [inspectedTrack, setInspectedTrack] = useState<InspectedTrack | null>(null);
  const [canDirectCopy, setCanDirectCopy] = useState(false);
  const [isInspecting, setIsInspecting] = useState(false);
  const [activeJobId, setActiveJobId] = useState<string | null>(null);
  const [progress, setProgress] = useState<JobProgress>({
    stageLabel: "Conectando...",
    downloadedBytes: 0,
    percent: null
  });
  const [error, setError] = useState<UserFacingError | null>(null);
  const [isCancelling, setIsCancelling] = useState(false);
  const [isDraggingFile, setIsDraggingFile] = useState(false);

  const probeSeqRef = useRef(0);
  const directCopySeqRef = useRef(0);
  const activeJobIdRef = useRef<string | null>(null);
  const inspectingKeyRef = useRef<string | null>(null);
  const mountedRef = useRef(true);
  const latestInputRef = useRef({ sourceKind, inputValue });
  latestInputRef.current = { sourceKind, inputValue };

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  useEffect(() => {
    const seq = ++directCopySeqRef.current;
    if (!inspectedTrack) {
      setCanDirectCopy(false);
      return;
    }
    void audexClient
      .isDirectCopyAvailable(inspectedTrack.canDirectCopyCheckKey, settings)
      .then((allowed) => {
        if (seq === directCopySeqRef.current) {
          setCanDirectCopy(allowed);
        }
      });
  }, [inspectedTrack, settings]);

  const clearInspected = useCallback(() => {
    probeSeqRef.current += 1;
    setInspectedTrack(null);
    setCanDirectCopy(false);
    setError(null);
  }, []);

  const setInputValue = useCallback(
    (value: string) => {
      setInputValueState(value);
      clearInspected();
    },
    [clearInspected]
  );

  const switchTab = useCallback(
    (next: ActiveTab) => {
      if (activeJobIdRef.current !== null) return;
      setActiveTabState(next);
      if (next !== "downloads" && next !== sourceKind) {
        setSourceKind(next);
        clearInspected();
      }
    },
    [clearInspected, sourceKind]
  );

  const inspectWith = useCallback(async (kind: SourceKind, rawValue: string) => {
    if (activeJobIdRef.current !== null) return;
    const trimmed = rawValue.trim();
    if (!trimmed) {
      setError({
        headline: "No se pudo completar",
        summary: "Pega un enlace o selecciona un archivo primero.",
        remediation: null,
        retryable: false
      });
      return;
    }

    const requestKey = `${kind}:${trimmed}`;
    if (inspectingKeyRef.current === requestKey) {
      return;
    }

    inspectingKeyRef.current = requestKey;
    const seq = ++probeSeqRef.current;
    setError(null);
    setIsInspecting(true);
    try {
      const track = await audexClient.inspectSource(kind, trimmed);
      const latest = latestInputRef.current;
      if (
        !mountedRef.current ||
        seq !== probeSeqRef.current ||
        latest.sourceKind !== kind ||
        latest.inputValue.trim() !== trimmed
      ) {
        return;
      }
      setInspectedTrack(track);
    } catch (err) {
      if (mountedRef.current && seq === probeSeqRef.current) {
        setError(err as UserFacingError);
      }
    } finally {
      if (inspectingKeyRef.current === requestKey) {
        inspectingKeyRef.current = null;
      }
      if (mountedRef.current && seq === probeSeqRef.current) {
        setIsInspecting(false);
      }
    }
  }, []);

  const inspect = useCallback(async () => {
    if (activeJobIdRef.current !== null) return;
    await inspectWith(sourceKind, inputValue);
  }, [inputValue, inspectWith, sourceKind]);

  const pickLocalFile = useCallback(async () => {
    if (activeJobIdRef.current !== null) return;
    const picked = await audexClient.pickAudioFile();
    if (!picked || !mountedRef.current || activeJobIdRef.current !== null) return;
    setInputValueState(picked);
    clearInspected();
    await inspectWith("localFile", picked);
  }, [clearInspected, inspectWith]);

  const handleFileDrop = useCallback(
    (filePath: string) => {
      if (activeJobIdRef.current !== null) return;
      setActiveTabState("localFile");
      setSourceKind("localFile");
      setInputValueState(filePath);
      clearInspected();
      void inspectWith("localFile", filePath);
    },
    [clearInspected, inspectWith]
  );

  useEffect(() => {
    let cleanup: (() => void) | undefined;
    let active = true;
    void audexClient
      .subscribeFileDrop({
        onDragStateChange: (dragging) => {
          if (active && activeJobId === null) {
            setIsDraggingFile(dragging);
          }
        },
        onFileDrop: (filePath) => {
          if (active) {
            handleFileDrop(filePath);
          }
        }
      })
      .then((unlisten) => {
        if (active) {
          cleanup = unlisten;
        } else {
          unlisten();
        }
      });

    return () => {
      active = false;
      cleanup?.();
    };
  }, [activeJobId, handleFileDrop]);

  const start = useCallback(async () => {
    if (activeJobIdRef.current !== null) return;
    const trimmed = inputValue.trim();
    if (!trimmed) {
      setError({
        headline: "No se pudo completar",
        summary: "Indica un enlace web o archivo local para comenzar.",
        remediation: null,
        retryable: false
      });
      return;
    }

    const jobId = crypto.randomUUID();
    activeJobIdRef.current = jobId;
    setActiveJobId(jobId);
    setIsCancelling(false);
    setError(null);
    setProgress({ stageLabel: "Conectando...", downloadedBytes: 0, percent: null });

    try {
      const completed = await audexClient.startExport(
        jobId,
        sourceKind,
        trimmed,
        settings,
        (nextProgress) => {
          if (mountedRef.current) setProgress(nextProgress);
        },
        (track) => {
          if (mountedRef.current) setInspectedTrack(track);
        }
      );
      if (mountedRef.current) {
        await callbacks.onCompleted(completed);
      }
    } catch (err) {
      if (mountedRef.current) {
        setError(err as UserFacingError);
      }
    } finally {
      activeJobIdRef.current = null;
      if (mountedRef.current) {
        setActiveJobId(null);
        setIsCancelling(false);
      }
    }
  }, [callbacks, inputValue, settings, sourceKind]);

  const cancel = useCallback(async () => {
    if (!activeJobId) return;
    setIsCancelling(true);
    try {
      await audexClient.cancelExport(activeJobId);
    } catch (err) {
      setIsCancelling(false);
      setError(err as UserFacingError);
    }
  }, [activeJobId]);

  const dismissError = useCallback(() => {
    setError(null);
  }, []);

  return {
    activeTab,
    sourceKind,
    inputValue,
    inspectedTrack,
    canDirectCopy,
    isInspecting,
    isRunning: activeJobId !== null,
    isCancelling,
    isDraggingFile,
    progress,
    error,
    setInputValue,
    switchTab,
    inspect,
    pickLocalFile,
    start,
    cancel,
    dismissError
  };
}
