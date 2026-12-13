import type {
  AudioFormat,
  ExportSettings,
  QualityPreset,
  SourceKind,
  VolumePreset
} from "../../services/contracts";
import { DestinationPicker } from "./DestinationPicker";
import { FormatSelector } from "./FormatSelector";
import { OptionsPanel } from "./OptionsPanel";
import { PrimaryAction } from "./PrimaryAction";
import { QualitySelector } from "./QualitySelector";
import { VolumeProfiles } from "./VolumeProfiles";

interface InspectorProps {
  settings: ExportSettings;
  sourceKind: SourceKind;
  dimmed: boolean;
  locked: boolean;
  onFormatChange: (fmt: AudioFormat) => void;
  onQualityChange: (preset: QualityPreset) => void;
  onManualBitrateChange: (kbps: number) => void;
  onVolumeChange: (preset: VolumePreset) => void;
  onCustomLoudnessApply: (lufs: number, truePeak: number) => void;
  onCheckQualityChange: (checked: boolean) => void;
  onSplitChaptersChange: (checked: boolean) => void;
  onPickDestination: () => void;
  onStartExport: () => void;
}

export function Inspector({
  settings,
  sourceKind,
  dimmed,
  locked,
  onFormatChange,
  onQualityChange,
  onManualBitrateChange,
  onVolumeChange,
  onCustomLoudnessApply,
  onCheckQualityChange,
  onSplitChaptersChange,
  onPickDestination,
  onStartExport
}: InspectorProps) {
  return (
    <aside
      aria-label="Inspector de exportación"
      className={`glass-surface relative z-1 flex min-h-0 flex-col border-l border-[var(--border-hairline)] bg-[var(--surface-inspector)] backdrop-blur-2xl backdrop-saturate-140 transition-[background-color,border-color,opacity] duration-200 ${
        dimmed ? "pointer-events-none opacity-48" : ""
      }`}
    >
      <div
        className={`no-scrollbar min-h-0 flex-1 overflow-y-auto transition-opacity duration-200 ${
          locked ? "pointer-events-none opacity-55" : ""
        }`}
      >
        <FormatSelector
          value={settings.format}
          disabled={locked}
          onChange={onFormatChange}
        />
        <QualitySelector
          value={settings.quality}
          manualBitrateKbps={settings.manualBitrateKbps}
          disabled={locked}
          onChange={onQualityChange}
          onBitrateChange={onManualBitrateChange}
        />
        <VolumeProfiles
          value={settings.volume}
          customLufs={settings.customLufs}
          customTruePeak={settings.customTruePeak}
          disabled={locked}
          onChange={onVolumeChange}
          onApplyCustom={onCustomLoudnessApply}
        />
        <OptionsPanel
          checkQualityAfter={settings.checkQualityAfter}
          splitChapters={settings.splitChapters}
          disabled={locked}
          onToggleCheckQuality={onCheckQualityChange}
          onToggleSplitChapters={onSplitChaptersChange}
        />
        <DestinationPicker
          destinationDir={settings.destinationDir}
          disabled={locked}
          onPick={onPickDestination}
        />
      </div>

      <PrimaryAction
        sourceKind={sourceKind}
        format={settings.format}
        busy={locked}
        onStart={onStartExport}
      />
    </aside>
  );
}
