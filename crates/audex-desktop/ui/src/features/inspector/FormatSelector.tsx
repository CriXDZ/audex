import { SegmentedControl } from "../../components/ui/SegmentedControl";
import type { AudioFormat } from "../../services/contracts";

interface FormatSelectorProps {
  value: AudioFormat;
  disabled: boolean;
  onChange: (format: AudioFormat) => void;
}

export function FormatSelector({ value, disabled, onChange }: FormatSelectorProps) {
  return (
    <section className="border-b border-[var(--border-hairline)] px-[22px] py-[11px]">
      <div className="mb-[7px] flex min-h-[18px] items-center justify-between">
        <span className="text-[11.5px] font-semibold uppercase tracking-[0.04em] text-[var(--text-secondary)]">
          Formato
        </span>
      </div>
      <SegmentedControl
        layoutGroupId="inspector-format"
        ariaLabel="Formato de salida"
        value={value}
        disabled={disabled}
        onChange={onChange}
        options={[
          { value: "Opus", label: "OPUS" },
          { value: "Mp3", label: "MP3" },
          { value: "M4a", label: "M4A" },
          { value: "Flac", label: "FLAC" },
          { value: "Wav", label: "WAV" }
        ]}
      />
    </section>
  );
}
