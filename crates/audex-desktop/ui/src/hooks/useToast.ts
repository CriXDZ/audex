import { useCallback, useEffect, useRef, useState } from "react";
import type { CompletedTrack } from "../services/contracts";
import type { AvailableUpdate } from "../services/updater";

const TOAST_DURATION_MS = 3500;
const UPDATE_TOAST_DURATION_MS = 6000;

export type ToastNotification =
  | { kind: "track"; item: CompletedTrack }
  | { kind: "update"; item: AvailableUpdate }
  | { kind: "updateReady"; item: AvailableUpdate };

export function useToast() {
  const [toast, setToast] = useState<ToastNotification | null>(null);
  const timerRef = useRef<number | undefined>(undefined);
  const remainingRef = useRef<number>(TOAST_DURATION_MS);
  const startedAtRef = useRef<number>(0);
  const pausedRef = useRef<boolean>(false);
  const hasToastRef = useRef<boolean>(false);

  const clearTimer = useCallback(() => {
    if (timerRef.current !== undefined) {
      window.clearTimeout(timerRef.current);
      timerRef.current = undefined;
    }
  }, []);

  const dismiss = useCallback(() => {
    clearTimer();
    hasToastRef.current = false;
    setToast(null);
  }, [clearTimer]);

  const scheduleRemaining = useCallback(() => {
    clearTimer();
    if (pausedRef.current || document.hidden) return;
    startedAtRef.current = performance.now();
    timerRef.current = window.setTimeout(() => {
      timerRef.current = undefined;
      hasToastRef.current = false;
      setToast(null);
    }, remainingRef.current);
  }, [clearTimer]);

  const present = useCallback(
    (item: ToastNotification, duration: number) => {
      hasToastRef.current = true;
      pausedRef.current = false;
      remainingRef.current = duration;
      setToast(item);
      scheduleRemaining();
    },
    [scheduleRemaining]
  );

  const show = useCallback(
    (item: CompletedTrack) => {
      present({ kind: "track", item }, TOAST_DURATION_MS);
    },
    [present]
  );

  const showUpdate = useCallback(
    (item: AvailableUpdate) => {
      present({ kind: "update", item }, UPDATE_TOAST_DURATION_MS);
    },
    [present]
  );

  const showUpdateReady = useCallback(
    (item: AvailableUpdate) => {
      present({ kind: "updateReady", item }, UPDATE_TOAST_DURATION_MS);
    },
    [present]
  );

  const pause = useCallback(() => {
    if (timerRef.current === undefined) return;
    clearTimer();
    pausedRef.current = true;
    const elapsed = performance.now() - startedAtRef.current;
    remainingRef.current = Math.max(150, remainingRef.current - elapsed);
  }, [clearTimer]);

  const resume = useCallback(() => {
    pausedRef.current = false;
    if (!hasToastRef.current) return;
    scheduleRemaining();
  }, [scheduleRemaining]);

  useEffect(() => clearTimer, [clearTimer]);

  useEffect(() => {
    const onVisibility = () => {
      if (document.hidden) {
        pause();
      } else {
        resume();
      }
    };
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, [pause, resume]);

  return { toast, show, showUpdate, showUpdateReady, dismiss, pause, resume };
}
