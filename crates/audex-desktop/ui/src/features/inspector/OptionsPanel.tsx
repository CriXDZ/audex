import { Switch } from "../../components/ui/Switch";

interface OptionsPanelProps {
  checkQualityAfter: boolean;
  splitChapters: boolean;
  disabled: boolean;
  onToggleCheckQuality: (checked: boolean) => void;
  onToggleSplitChapters: (checked: boolean) => void;
}

export function OptionsPanel({
  checkQualityAfter,
  splitChapters,
  disabled,
  onToggleCheckQuality,
  onToggleSplitChapters
}: OptionsPanelProps) {
  return (
    <section className="border-b border-[var(--border-hairline)] px-[22px] py-[11px]">
      <div className="mb-[7px] flex min-h-[18px] items-center justify-between">
        <span className="text-[11.5px] font-semibold uppercase tracking-[0.04em] text-[var(--text-secondary)]">
          Opciones
        </span>
      </div>
      <div className="flex flex-col gap-1">
        <Switch
          id="analyze-checkbox"
          label="Revisar calidad al terminar"
          checked={checkQualityAfter}
          disabled={disabled}
          onChange={onToggleCheckQuality}
        />
        <Switch
          id="chapters-checkbox"
          label="Separar por capítulos"
          checked={splitChapters}
          disabled={disabled}
          onChange={onToggleSplitChapters}
        />
      </div>
    </section>
  );
}
