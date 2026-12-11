import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { SPRING_CONTROL, SPRING_OVERLAY } from "../../lib/motion";
import type { VolumePreset } from "../../services/contracts";

interface VolumePopoverProps {
  open: boolean;
  value: VolumePreset;
  customLufs: number;
  customTruePeak: number;
  disabled: boolean;
  onSelect: (preset: VolumePreset) => void;
  onApplyCustom: (lufs: number, truePeak: number) => void;
  onClose: () => void;
}

export function VolumePopover({
  open,
  value,
  customLufs,
  customTruePeak,
  disabled,
  onSelect,
  onApplyCustom,
  onClose
}: VolumePopoverProps) {
  const [lufsDraft, setLufsDraft] = useState(customLufs.toFixed(1));
  const [tpDraft, setTpDraft] = useState(customTruePeak.toFixed(1));
  const [showCustomFields, setShowCustomFields] = useState(value === "custom");
  const containerRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    setLufsDraft(customLufs.toFixed(1));
    setTpDraft(customTruePeak.toFixed(1));
  }, [customLufs, customTruePeak]);

  useEffect(() => {
    if (value === "custom") {
      setShowCustomFields(true);
    }
  }, [value]);

  useEffect(() => {
    if (!open) return;
    const handleOutside = (e: MouseEvent) => {
      if (containerRef.current && !containerRef.current.contains(e.target as Node)) {
        onClose();
      }
    };
    const handleEsc = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onClose();
      }
    };
    document.addEventListener("mousedown", handleOutside);
    window.addEventListener("keydown", handleEsc);
    return () => {
      document.removeEventListener("mousedown", handleOutside);
      window.removeEventListener("keydown", handleEsc);
    };
  }, [open, onClose]);

  const applyCustom = () => {
    const rawLufs = Number.parseFloat(lufsDraft);
    const rawTp = Number.parseFloat(tpDraft);
    const clampedLufs = Number.isFinite(rawLufs) ? Math.min(-5, Math.max(-70, rawLufs)) : -15.0;
    const clampedTp = Number.isFinite(rawTp) ? Math.min(0, Math.max(-9, rawTp)) : -1.5;
    setLufsDraft(clampedLufs.toFixed(1));
    setTpDraft(clampedTp.toFixed(1));
    onApplyCustom(clampedLufs, clampedTp);
    onClose();
  };

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          ref={containerRef}
          role="dialog"
          aria-label="Perfiles adicionales de volumen"
          initial={{ opacity: 0, y: -6, scale: 0.97 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          exit={{ opacity: 0, y: -4, scale: 0.97 }}
          transition={SPRING_OVERLAY}
          onClick={(e) => e.stopPropagation()}
          className="glass-surface absolute top-9 right-[18px] left-[18px] z-40 rounded-[14px] border border-[var(--border-strong)] bg-[var(--surface-popover)] p-2 backdrop-blur-2xl backdrop-saturate-180"
          style={{ transformOrigin: "top right", boxShadow: "var(--shadow-elevated)" }}
        >
          <div className="flex flex-col gap-[5px]">
            {(
              [
                { id: "portable", label: "Portátil", meta: "-16 LUFS" },
                { id: "broadcast", label: "Radio / Podcast", meta: "-23 LUFS" },
                { id: "custom", label: "Personalizado", meta: "LUFS / dBTP" }
              ] as const
            ).map((opt) => {
              const active = value === opt.id;
              return (
                <motion.button
                  key={opt.id}
                  type="button"
                  disabled={disabled}
                  whileTap={disabled ? undefined : { scale: 0.97 }}
                  transition={SPRING_CONTROL}
                  onClick={() => {
                    if (opt.id === "custom") {
                      setShowCustomFields(true);
                      onSelect("custom");
                    } else {
                      setShowCustomFields(false);
                      onSelect(opt.id);
                      onClose();
                    }
                  }}
                  style={{ boxShadow: active ? "var(--shadow-card-active)" : "var(--shadow-card)" }}
                  className={`flex h-[34px] w-full items-center justify-between rounded-[9px] border px-[11px] text-[12.5px] text-[var(--text-primary)] transition-colors ${
                    active
                      ? "border-[var(--border-strong)] bg-[var(--surface-card-active)] font-semibold"
                      : "border-[var(--border-hairline)] bg-[var(--surface-card)] hover:border-[var(--border-strong)] hover:bg-[var(--surface-card-hover)]"
                  }`}
                >
                  <span>{opt.label}</span>
                  <span
                    className={`tabular-mono text-[11.5px] ${
                      active ? "text-[var(--accent-text)]" : "text-[var(--text-tertiary)]"
                    }`}
                  >
                    {opt.meta}
                  </span>
                </motion.button>
              );
            })}
          </div>

          {showCustomFields && (
            <div className="mt-2 flex flex-col gap-2 border-t border-[var(--border-hairline)] pt-2">
              <div className="grid grid-cols-2 gap-2">
                <label className="flex flex-col gap-1 text-[11px] text-[var(--text-secondary)]">
                  <span>Objetivo (LUFS)</span>
                  <input
                    type="number"
                    min={-70}
                    max={-5}
                    step={0.5}
                    disabled={disabled}
                    value={lufsDraft}
                    onChange={(e) => setLufsDraft(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") {
                        e.preventDefault();
                        applyCustom();
                      }
                    }}
                    className="tabular-mono h-[30px] rounded-lg border border-[var(--border-hairline)] bg-[var(--surface-well)] px-[9px] text-[12px] text-[var(--text-primary)] outline-none focus:border-[var(--border-strong)]"
                  />
                </label>
                <label className="flex flex-col gap-1 text-[11px] text-[var(--text-secondary)]">
                  <span>Techo (dBTP)</span>
                  <input
                    type="number"
                    min={-9}
                    max={0}
                    step={0.5}
                    disabled={disabled}
                    value={tpDraft}
                    onChange={(e) => setTpDraft(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") {
                        e.preventDefault();
                        applyCustom();
                      }
                    }}
                    className="tabular-mono h-[30px] rounded-lg border border-[var(--border-hairline)] bg-[var(--surface-well)] px-[9px] text-[12px] text-[var(--text-primary)] outline-none focus:border-[var(--border-strong)]"
                  />
                </label>
              </div>
              <motion.button
                type="button"
                disabled={disabled}
                whileTap={disabled ? undefined : { scale: 0.97 }}
                transition={SPRING_CONTROL}
                onClick={applyCustom}
                style={{ boxShadow: "var(--shadow-card)" }}
                className="inline-flex h-[30px] w-full items-center justify-center rounded-lg border border-[var(--border-strong)] bg-[var(--surface-card-active)] text-[12px] font-semibold text-[var(--text-primary)] transition-colors hover:bg-[var(--surface-card-hover)]"
              >
                Aplicar
              </motion.button>
            </div>
          )}
        </motion.div>
      )}
    </AnimatePresence>
  );
}
