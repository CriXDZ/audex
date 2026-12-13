import { useCallback, useEffect, useState } from "react";
import { audexClient } from "../services/audexClient";
import type {
  AudioFormat,
  ExportSettings,
  QualityPreset,
  VolumePreset
} from "../services/contracts";

const CUSTOM_OUTPUT_DIR_KEY = "audex.custom_output_dir";

function readSavedCustomDir(): string {
  try {
    return window.localStorage.getItem(CUSTOM_OUTPUT_DIR_KEY)?.trim() ?? "";
  } catch {
    return "";
  }
}

export function useExportSettings() {
  const [settings, setSettings] = useState<ExportSettings>(() => ({
    format: "Opus",
    quality: "best",
    manualBitrateKbps: 192,
    volume: "original",
    customLufs: -15.0,
    customTruePeak: -1.5,
    checkQualityAfter: false,
    splitChapters: false,
    destinationDir: readSavedCustomDir()
  }));
  const [destinationReady, setDestinationReady] = useState(() => readSavedCustomDir().length > 0);

  useEffect(() => {
    if (destinationReady) return;
    let cancelled = false;
    void audexClient.getDefaultDestination().then((dir) => {
      if (cancelled) return;
      setSettings((prev) => ({
        ...prev,
        destinationDir: prev.destinationDir || dir
      }));
      setDestinationReady(true);
    });
    return () => {
      cancelled = true;
    };
  }, [destinationReady]);

  const setFormat = useCallback((format: AudioFormat) => {
    setSettings((prev) => ({ ...prev, format }));
  }, []);

  const setQuality = useCallback((quality: QualityPreset) => {
    setSettings((prev) => ({ ...prev, quality }));
  }, []);

  const setManualBitrate = useCallback((manualBitrateKbps: number) => {
    setSettings((prev) => ({ ...prev, manualBitrateKbps }));
  }, []);

  const setVolume = useCallback((volume: VolumePreset) => {
    setSettings((prev) => ({ ...prev, volume }));
  }, []);

  const setCustomLoudness = useCallback((customLufs: number, customTruePeak: number) => {
    setSettings((prev) => ({
      ...prev,
      volume: "custom",
      customLufs,
      customTruePeak
    }));
  }, []);

  const setCheckQualityAfter = useCallback((checkQualityAfter: boolean) => {
    setSettings((prev) => ({ ...prev, checkQualityAfter }));
  }, []);

  const setSplitChapters = useCallback((splitChapters: boolean) => {
    setSettings((prev) => ({ ...prev, splitChapters }));
  }, []);

  const chooseDestination = useCallback(async () => {
    const picked = await audexClient.pickDestinationFolder();
    if (!picked) return null;
    try {
      window.localStorage.setItem(CUSTOM_OUTPUT_DIR_KEY, picked);
    } catch {
      // Ignorar si almacenamiento local no esta disponible
    }
    setSettings((prev) => ({ ...prev, destinationDir: picked }));
    setDestinationReady(true);
    return picked;
  }, []);

  return {
    settings,
    destinationReady,
    setFormat,
    setQuality,
    setManualBitrate,
    setVolume,
    setCustomLoudness,
    setCheckQualityAfter,
    setSplitChapters,
    chooseDestination
  };
}
