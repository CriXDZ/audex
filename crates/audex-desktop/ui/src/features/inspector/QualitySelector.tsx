import { useEffect, useState } from "react";
import { SegmentedControl } from "../../components/ui/SegmentedControl";
import type { QualityPreset } from "../../services/contracts";

interface QualitySelectorProps {
  value: QualityPreset;
  manualBitrateKbps: number;
  disabled: boolean;
  onChange: (preset: QualityPreset) => void;
  onBitrateChange: (kbps: number) => void;
}

export function QualitySelector({
  value,
  manualBitrateKbps,
  disabled,
  onChange,
  onBitrateChange
}: QualitySelectorProps) {
  const [bitrateDraft, setBitrateDraft] = useState(String(manualBitrateKbps));

  useEffect(() => {
    setBitrateDraft((prev) => {
      const parsed = Number.parseInt(prev, 10);
      return parsed === manualBitrateKbps ? prev : String(manualBitrateKbps);
    });
  }, [manualBitrateKbps]);

  return (
    <section className="border-b border-[var(--border-hairline)] px-[22px] py-[11px]">
      <div className="mb-[7px] flex min-h-[18px] items-center justify-between">
        <span className="text-[11.5px] font-semibold uppercase tracking-[0.04em] text-[var(--text-secondary)]">
          Calidad
        </span>

        {value === "manual" && (
          <div className="inline-flex h-6 items-center gap-1.5 rounded-[7px] border border-[var(--border-hairline)] bg-[var(--surface-card)] px-2">
            <input
              type="number"
              min={32}
              max={1411}
              step={32}
              disabled={disabled}
              aria-label="Bitrate en kbps"
              value={bitrateDraft}
              onChange={(e) => {
                const raw = e.target.value;
                setBitrateDraft(raw);
                const parsed = Number.parseInt(raw, 10);
                if (Number.isFinite(parsed) && parsed > 0) {
                  onBitrateChange(parsed);
                }
              }}
              onBlur={() => {
                const parsed = Number.parseInt(bitrateDraft, 10);
                const valid = Number.isFinite(parsed)
                  ? Math.min(1411, Math.max(32, parsed))
                  : 192;
                setBitrateDraft(String(valid));
                onBitrateChange(valid);
              }}
              className="tabular-mono w-12 bg-transparent text-right text-[12px] text-[var(--text-primary)] outline-none"
            />
            <span className="tabular-mono text-[11px] text-[var(--text-tertiary)]">kbps</span>
          </div>
        )}
      </div>

      <SegmentedControl
        layoutGroupId="inspector-quality"
        ariaLabel="Nivel de calidad"
        value={value}
        disabled={disabled}
        onChange={onChange}
        options={[
          { value: "best", label: "Óptima", title: "Selección automática óptima según el formato" },
          { value: "lossless", label: "Sin pérdida", title: "Sin pérdida (FLAC / WAV)" },
          { value: "high", label: "Alta", title: "Alta calidad" },
          { value: "manual", label: "Manual", title: "Bitrate manual en kbps" }
        ]}
      />
    </section>
  );
}
