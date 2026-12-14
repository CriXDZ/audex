import { useCallback, useEffect, useRef, useState } from "react";
import { audexClient } from "../services/audexClient";
import type { CompletedTrack, FolderTrack } from "../services/contracts";

export function useDownloadsFolder(destinationDir: string, destinationReady: boolean) {
  const [tracks, setTracks] = useState<FolderTrack[]>([]);
  const [coverMap, setCoverMap] = useState<Record<string, string | null>>({});
  const inflightRef = useRef<Map<string, Promise<string | null>>>(new Map());
  const coverMapRef = useRef<Record<string, string | null>>({});
  const refreshSeqRef = useRef(0);
  const mountedRef = useRef(true);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  useEffect(() => {
    coverMapRef.current = coverMap;
  }, [coverMap]);

  const refresh = useCallback(
    async (dirOverride?: string): Promise<FolderTrack[]> => {
      const targetDir = (dirOverride ?? destinationDir).trim();
      if (!targetDir) return [];
      const seq = ++refreshSeqRef.current;
      const list = await audexClient.listFolderTracks(targetDir);
      if (!mountedRef.current || seq !== refreshSeqRef.current) {
        return list;
      }
      setTracks(list);
      return list;
    },
    [destinationDir]
  );

  useEffect(() => {
    if (!destinationReady || !destinationDir) return;
    void refresh(destinationDir);
  }, [destinationDir, destinationReady, refresh]);

  const requestCover = useCallback(async (trackId: string): Promise<string | null> => {
    if (trackId in coverMapRef.current) {
      return coverMapRef.current[trackId];
    }
    const existing = inflightRef.current.get(trackId);
    if (existing) {
      return existing;
    }

    const promise = audexClient
      .getTrackCover(trackId)
      .then((src) => {
        if (!mountedRef.current) return src;
        if (!(trackId in coverMapRef.current)) {
          coverMapRef.current = { ...coverMapRef.current, [trackId]: src };
        }
        setCoverMap((prev) => (trackId in prev ? prev : { ...prev, [trackId]: src }));
        return src;
      })
      .catch(() => null)
      .finally(() => {
        inflightRef.current.delete(trackId);
      });

    inflightRef.current.set(trackId, promise);
    return promise;
  }, []);

  const seedCompletedTrack = useCallback((completed: CompletedTrack) => {
    if (completed.coverUrl) {
      coverMapRef.current = { ...coverMapRef.current, [completed.trackId]: completed.coverUrl };
      setCoverMap((prev) => ({ ...prev, [completed.trackId]: completed.coverUrl }));
    } else {
      if (completed.trackId in coverMapRef.current) {
        const nextRef = { ...coverMapRef.current };
        delete nextRef[completed.trackId];
        coverMapRef.current = nextRef;
      }
      setCoverMap((prev) => {
        if (!(completed.trackId in prev)) return prev;
        const copy = { ...prev };
        delete copy[completed.trackId];
        return copy;
      });
    }
  }, []);

  const deleteTrack = useCallback(
    async (trackId: string): Promise<void> => {
      await audexClient.deleteTrack(trackId, destinationDir);
      setTracks((prev) => prev.filter((item) => item.id !== trackId));
      if (trackId in coverMapRef.current) {
        const nextRef = { ...coverMapRef.current };
        delete nextRef[trackId];
        coverMapRef.current = nextRef;
      }
      setCoverMap((prev) => {
        if (!(trackId in prev)) return prev;
        const copy = { ...prev };
        delete copy[trackId];
        return copy;
      });
      await refresh(destinationDir);
    },
    [destinationDir, refresh]
  );

  const openFolder = useCallback(async (): Promise<void> => {
    await audexClient.openFolder(destinationDir || ".");
  }, [destinationDir]);

  const revealTrack = useCallback(
    async (trackId: string): Promise<void> => {
      await audexClient.revealTrack(trackId, destinationDir || ".");
    },
    [destinationDir]
  );

  return {
    tracks,
    coverMap,
    refresh,
    requestCover,
    seedCompletedTrack,
    deleteTrack,
    openFolder,
    revealTrack
  };
}
