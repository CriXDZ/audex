import { useCallback, useEffect, useRef, useState } from "react";
import type { CompletedTrack } from "../services/contracts";

const TOAST_DURATION_MS = 3500;

export function useToast() {
  const [toast, setToast] = useState<CompletedTrack | null>(null);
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

  const show = useCallback(
    (item: CompletedTrack) => {
      hasToastRef.current = true;
      pausedRef.current = false;
      remainingRef.current = TOAST_DURATION_MS;
      setToast(item);
      scheduleRemaining();
    },
    [scheduleRemaining]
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

  return { toast, show, dismiss, pause, resume };
}
