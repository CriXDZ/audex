import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { FolderTrack } from "../services/contracts";

export function useAudioPlayer(
  tracks: FolderTrack[],
  requestCover: (trackId: string) => Promise<string | null>
) {
  const audioRef = useRef<HTMLAudioElement | null>(null);
  const [currentTrackId, setCurrentTrackId] = useState<string | null>(null);
  const [isPlaying, setIsPlaying] = useState(false);
  const [currentTime, setCurrentTime] = useState(0);
  const [duration, setDuration] = useState(0);
  const [volume, setVolumeState] = useState(0.9);
  const [isMuted, setIsMuted] = useState(false);
  const [isSeeking, setIsSeeking] = useState(false);
  const pendingAutoplayRef = useRef(false);

  const currentIndex = useMemo(() => {
    if (tracks.length === 0) return -1;
    if (!currentTrackId) return 0;
    const found = tracks.findIndex((t) => t.id === currentTrackId);
    return found >= 0 ? found : 0;
  }, [tracks, currentTrackId]);

  const currentTrack = currentIndex >= 0 ? tracks[currentIndex] : null;

  useEffect(() => {
    if (tracks.length === 0) {
      setCurrentTrackId(null);
      setIsPlaying(false);
      setCurrentTime(0);
      setDuration(0);
      const audio = audioRef.current;
      if (audio) {
        audio.pause();
        audio.removeAttribute("src");
      }
      return;
    }

    if (!currentTrackId || !tracks.some((t) => t.id === currentTrackId)) {
      const nextTrack = tracks[0];
      setCurrentTrackId(nextTrack.id);
      setIsPlaying(false);
      setCurrentTime(0);
      setDuration(nextTrack.durationSeconds ?? 0);
    }
  }, [tracks, currentTrackId]);

  useEffect(() => {
    if (!currentTrack) return;
    void requestCover(currentTrack.id);
  }, [currentTrack, requestCover]);

  useEffect(() => {
    const audio = audioRef.current;
    if (!audio || !currentTrack) return;

    const needsLoad = audio.getAttribute("data-track-id") !== currentTrack.id;
    if (!needsLoad) return;

    audio.setAttribute("data-track-id", currentTrack.id);
    audio.src = currentTrack.streamUrl;
    audio.load();
    setCurrentTime(0);
    setDuration(currentTrack.durationSeconds ?? 0);

    if (pendingAutoplayRef.current) {
      pendingAutoplayRef.current = false;
      void audio.play().catch(() => setIsPlaying(false));
    } else {
      audio.pause();
      setIsPlaying(false);
    }
  }, [currentTrack]);

  useEffect(() => {
    const audio = audioRef.current;
    return () => {
      if (audio) {
        audio.pause();
      }
    };
  }, []);

  useEffect(() => {
    const audio = audioRef.current;
    if (!audio) return;
    audio.volume = volume;
    audio.muted = isMuted;
  }, [volume, isMuted]);

  const stepTrack = useCallback(
    (delta: number, autoplay: boolean) => {
      if (tracks.length === 0) return;
      const audio = audioRef.current;
      if (delta < 0 && audio && audio.currentTime > 3) {
        audio.currentTime = 0;
        setCurrentTime(0);
        return;
      }
      const base = currentIndex >= 0 ? currentIndex : 0;
      const nextIdx = (base + delta + tracks.length) % tracks.length;
      const nextTrack = tracks[nextIdx];
      pendingAutoplayRef.current = autoplay;
      setCurrentTrackId(nextTrack.id);
    },
    [currentIndex, tracks]
  );

  const togglePlay = useCallback(() => {
    const audio = audioRef.current;
    if (!audio || !currentTrack) return;
    if (audio.paused) {
      void audio.play().catch(() => setIsPlaying(false));
    } else {
      audio.pause();
    }
  }, [currentTrack]);

  const playTrackById = useCallback(
    (trackId: string) => {
      if (currentTrack?.id === trackId) {
        togglePlay();
        return;
      }
      if (!tracks.some((t) => t.id === trackId)) return;
      pendingAutoplayRef.current = true;
      setCurrentTrackId(trackId);
    },
    [currentTrack?.id, togglePlay, tracks]
  );

  const selectTrackPaused = useCallback((trackId: string) => {
    pendingAutoplayRef.current = false;
    setCurrentTrackId(trackId);
    const audio = audioRef.current;
    if (audio) {
      audio.pause();
    }
    setIsPlaying(false);
  }, []);

  const previewSeek = useCallback(
    (fraction: number) => {
      if (!Number.isFinite(fraction)) return;
      setIsSeeking(true);
      const effectiveDuration =
        duration > 0 ? duration : (currentTrack?.durationSeconds ?? 0);
      if (effectiveDuration > 0) {
        setCurrentTime(Math.max(0, Math.min(1, fraction)) * effectiveDuration);
      }
    },
    [currentTrack?.durationSeconds, duration]
  );

  const commitSeek = useCallback(
    (fraction: number) => {
      if (!Number.isFinite(fraction)) {
        setIsSeeking(false);
        return;
      }
      const audio = audioRef.current;
      const effectiveDuration =
        audio && Number.isFinite(audio.duration) && audio.duration > 0
          ? audio.duration
          : duration;
      if (audio && effectiveDuration > 0) {
        const targetTime = Math.max(0, Math.min(1, fraction)) * effectiveDuration;
        audio.currentTime = targetTime;
        setCurrentTime(targetTime);
      }
      setIsSeeking(false);
    },
    [duration]
  );

  const setVolume = useCallback((next: number) => {
    if (!Number.isFinite(next)) return;
    const clamped = Math.max(0, Math.min(1, next));
    setVolumeState(clamped);
    if (clamped > 0) {
      setIsMuted(false);
    }
  }, []);

  const toggleMute = useCallback(() => {
    setIsMuted((prev) => !prev);
  }, []);

  const onAudioLoadedMetadata = useCallback(() => {
    const audio = audioRef.current;
    if (!audio) return;
    if (Number.isFinite(audio.duration) && audio.duration > 0) {
      setDuration(audio.duration);
    }
  }, []);

  const onAudioTimeUpdate = useCallback(() => {
    if (isSeeking) return;
    const audio = audioRef.current;
    if (!audio) return;
    if (Number.isFinite(audio.currentTime)) {
      setCurrentTime(audio.currentTime);
    }
    if (Number.isFinite(audio.duration) && audio.duration > 0) {
      setDuration(audio.duration);
    }
  }, [isSeeking]);

  const onAudioPlay = useCallback(() => setIsPlaying(true), []);
  const onAudioPause = useCallback(() => setIsPlaying(false), []);
  const onAudioEnded = useCallback(() => {
    if (tracks.length > 1) {
      stepTrack(1, true);
    } else {
      if (audioRef.current) {
        audioRef.current.currentTime = 0;
      }
      setCurrentTime(0);
      setIsPlaying(false);
    }
  }, [stepTrack, tracks.length]);

  return {
    audioRef,
    currentTrack,
    currentIndex,
    totalTracks: tracks.length,
    isPlaying,
    currentTime,
    duration,
    volume,
    isMuted,
    togglePlay,
    playTrackById,
    selectTrackPaused,
    next: () => stepTrack(1, true),
    previous: () => stepTrack(-1, isPlaying),
    previewSeek,
    commitSeek,
    setVolume,
    toggleMute,
    audioProps: {
      onLoadedMetadata: onAudioLoadedMetadata,
      onDurationChange: onAudioLoadedMetadata,
      onTimeUpdate: onAudioTimeUpdate,
      onPlay: onAudioPlay,
      onPause: onAudioPause,
      onEnded: onAudioEnded,
      onError: onAudioPause
    }
  };
}
