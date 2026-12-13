import { motion } from "motion/react";
import { useState } from "react";
import { HiChevronDown } from "react-icons/hi2";
import { SPRING_CONTROL, SPRING_INDICATOR } from "../../lib/motion";
import type { VolumePreset } from "../../services/contracts";
import { VolumePopover } from "./VolumePopover";

interface VolumeProfilesProps {
  value: VolumePreset;
  customLufs: number;
  customTruePeak: number;
  disabled: boolean;
  onChange: (preset: VolumePreset) => void;
  onApplyCustom: (lufs: number, truePeak: number) => void;
}

const PRIMARY_CARDS: Array<{ id: VolumePreset; title: string; subtitle: string }> = [
  { id: "original", title: "Original", subtitle: "Sin cambios" },
  { id: "preserveDynamics", title: "Sin recomprimir", subtitle: "Etiqueta de nivel" },
  { id: "balanced", title: "Equilibrado", subtitle: "-14 LUFS" },
  { id: "punchy", title: "Potente", subtitle: "-10.5 LUFS" }
];

const SECONDARY_LABELS: Partial<Record<VolumePreset, string>> = {
  portable: "Portátil",
  broadcast: "Radio / Podcast",
  custom: "Personalizado"
};

function getDescription(value: VolumePreset, customLufs: number, customTruePeak: number): string {
  switch (value) {
    case "original":
      return "Mantiene el volumen y dinámica exactamente como vienen de origen.";
    case "preserveDynamics":
      return "Guarda una etiqueta de volumen recomendada sin recomprimir el audio.";
    case "balanced":
      return "Ajusta el volumen al estándar de plataformas digitales (-14 LUFS) sin perder dinámica.";
    case "punchy":
      return "Aumenta la pegada y volumen constante con protección contra saturación.";
    case "portable":
      return "Volumen equilibrado ideal para escuchar con auriculares en movimiento.";
    case "broadcast":
      return "Estándar de radio y podcast con amplio margen dinámico.";
    case "custom":
      return `Sonoridad personalizada a ${customLufs.toFixed(1)} LUFS con techo de ${customTruePeak.toFixed(1)} dBTP.`;
  }
}

export function VolumeProfiles({
  value,
  customLufs,
  customTruePeak,
  disabled,
  onChange,
  onApplyCustom
}: VolumeProfilesProps) {
  const [popoverOpen, setPopoverOpen] = useState(false);
  const secondaryLabel = SECONDARY_LABELS[value];
  const isSecondary = Boolean(secondaryLabel);

  return (
    <section className="relative border-b border-[var(--border-hairline)] px-[22px] py-[11px]">
      <div className="mb-[7px] flex min-h-[18px] items-center justify-between">
        <span className="text-[11.5px] font-semibold uppercase tracking-[0.04em] text-[var(--text-secondary)]">
          Volumen
        </span>

        <motion.button
          type="button"
          disabled={disabled}
          aria-expanded={popoverOpen}
          whileTap={disabled ? undefined : { scale: 0.96 }}
          transition={SPRING_CONTROL}
          onClick={(e) => {
            e.stopPropagation();
            if (!disabled) setPopoverOpen((prev) => !prev);
          }}
          style={{ boxShadow: "var(--shadow-card)" }}
          className={`inline-flex h-6 shrink-0 items-center gap-[5px] rounded-[7px] border px-2 text-[11px] font-medium transition-colors ${
            isSecondary
              ? "border-[var(--border-strong)] bg-[var(--surface-card-active)] text-[var(--text-primary)]"
              : "border-[var(--border-hairline)] bg-[var(--surface-card)] text-[var(--text-secondary)] hover:bg-[var(--surface-card-hover)] hover:text-[var(--text-primary)]"
          }`}
        >
          {isSecondary && <span className="h-[5px] w-[5px] rounded-full bg-[#ff5a1f]" />}
          <span>{secondaryLabel ?? "Más perfiles"}</span>
          <HiChevronDown
            className={`h-3.5 w-3.5 transition-transform duration-200 ${
              popoverOpen ? "rotate-180" : ""
            }`}
          />
        </motion.button>
      </div>

      <div
        role="radiogroup"
        aria-label="Perfil de volumen"
        className="grid grid-cols-2 gap-1.5"
      >
        {PRIMARY_CARDS.map((card) => {
          const active = value === card.id;
          return (
            <motion.button
              key={card.id}
              type="button"
              role="radio"
              aria-checked={active}
              disabled={disabled}
              whileHover={disabled ? undefined : { scale: 1.01 }}
              whileTap={disabled ? undefined : { scale: 0.965 }}
              transition={SPRING_CONTROL}
              onClick={() => onChange(card.id)}
              style={{
                boxShadow: active ? undefined : "var(--shadow-card)"
              }}
              className={`relative z-0 flex flex-col items-start justify-center gap-px overflow-hidden rounded-[11px] border px-3 py-2 text-left transition-colors ${
                active
                  ? "border-[var(--border-strong)]"
                  : "border-[var(--border-hairline)] bg-[var(--surface-card)] hover:border-[var(--border-strong)] hover:bg-[var(--surface-card-hover)]"
              }`}
            >
              {active && (
                <motion.span
                  layoutId="inspector-volume-card"
                  aria-hidden="true"
                  transition={SPRING_INDICATOR}
                  style={{
                    background: "var(--surface-card-active)",
                    boxShadow: "var(--shadow-card-active)"
                  }}
                  className="absolute inset-0 -z-10 rounded-[10px]"
                />
              )}

              <span
                aria-hidden="true"
                className={`absolute top-[9px] right-[9px] h-1.5 w-1.5 rounded-full bg-[#ff5a1f] shadow-[0_0_8px_rgba(255,90,31,0.55)] transition duration-150 ${
                  active ? "scale-100 opacity-100" : "scale-60 opacity-0"
                }`}
              />
              <span className="text-[12.5px] font-semibold leading-tight text-[var(--text-primary)]">
                {card.title}
              </span>
              <span
                className={`text-[11px] leading-tight ${
                  active ? "text-[var(--text-secondary)]" : "text-[var(--text-tertiary)]"
                }`}
              >
                {card.subtitle}
              </span>
            </motion.button>
          );
        })}
      </div>

      <p className="mt-2 mb-0 text-[11.5px] leading-[1.38] text-[var(--text-secondary)]">
        {getDescription(value, customLufs, customTruePeak)}
      </p>

      <VolumePopover
        open={popoverOpen && !disabled}
        value={value}
        customLufs={customLufs}
        customTruePeak={customTruePeak}
        disabled={disabled}
        onSelect={onChange}
        onApplyCustom={onApplyCustom}
        onClose={() => setPopoverOpen(false)}
      />
    </section>
  );
}
