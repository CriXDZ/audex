import { motion } from "motion/react";
import type { RefObject } from "react";
import { HiFolder, HiLink } from "react-icons/hi2";
import { SPRING_CONTROL } from "../../lib/motion";
import type { SourceKind } from "../../services/contracts";

interface SourceInputProps {
  inputRef?: RefObject<HTMLInputElement | null>;
  sourceKind: SourceKind;
  value: string;
  disabled: boolean;
  isInspecting: boolean;
  isDraggingFile: boolean;
  onChange: (value: string) => void;
  onInspect: () => void;
  onPickFile: () => void;
}

export function SourceInput({
  inputRef,
  sourceKind,
  value,
  disabled,
  isInspecting,
  isDraggingFile,
  onChange,
  onInspect,
  onPickFile
}: SourceInputProps) {
  const placeholder =
    sourceKind === "url"
      ? "Pega un enlace multimedia público compatible..."
      : "Ruta de un archivo de audio o video, o suéltalo aquí";

  const auraActive = isInspecting || isDraggingFile;

  return (
    <div className="group relative mx-auto w-full max-w-[760px] shrink-0">
      <div
        aria-hidden="true"
        style={{ background: "var(--halo-focus)" }}
        className={`pointer-events-none absolute -inset-[3px] -z-10 rounded-[17px] blur-md transition-opacity duration-300 ${
          auraActive ? "opacity-95" : "opacity-0 group-focus-within:opacity-85"
        }`}
      />

      <div
        style={{ boxShadow: isDraggingFile ? undefined : "var(--shadow-input)" }}
        className={`glass-surface flex h-[52px] w-full items-center gap-2.5 rounded-[14px] border pr-2 pl-4 backdrop-blur-xl transition-colors duration-200 ${
          isDraggingFile
            ? "border-dashed border-[#ff5a1f]/85 bg-[#ff5a1f]/8"
            : "border-[var(--border-hairline)] bg-[var(--surface-input)] focus-within:border-[#ff5a1f]/55 focus-within:bg-[var(--surface-input-focus)]"
        }`}
      >
        <span
          aria-hidden="true"
          className="inline-flex h-[18px] w-[18px] shrink-0 items-center justify-center text-[var(--text-tertiary)]"
        >
          {sourceKind === "url" ? (
            <HiLink className="h-[18px] w-[18px]" />
          ) : (
            <HiFolder className="h-[18px] w-[18px]" />
          )}
        </span>

        <input
          ref={inputRef}
          type="text"
          value={value}
          disabled={disabled}
          placeholder={placeholder}
          autoComplete="off"
          spellCheck={false}
          aria-label={sourceKind === "url" ? "Enlace multimedia" : "Archivo local"}
          onChange={(e) => onChange(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !disabled) {
              e.preventDefault();
              onInspect();
            }
          }}
          className="h-full min-w-0 flex-1 border-none bg-transparent text-[14px] text-[var(--text-primary)] outline-none placeholder:text-[var(--text-tertiary)]"
        />

        {sourceKind === "localFile" && (
          <motion.button
            type="button"
            disabled={disabled}
            whileHover={disabled ? undefined : { scale: 1.015 }}
            whileTap={disabled ? undefined : { scale: 0.96 }}
            transition={SPRING_CONTROL}
            onClick={onPickFile}
            style={{ boxShadow: "var(--shadow-card)" }}
            className="inline-flex h-8 shrink-0 items-center justify-center rounded-[9px] border border-[var(--border-hairline)] bg-[var(--surface-card)] px-3 text-[12.5px] font-medium text-[var(--text-primary)] transition-colors hover:border-[var(--border-strong)] hover:bg-[var(--surface-card-hover)] disabled:opacity-45"
          >
            Elegir archivo
          </motion.button>
        )}

        <motion.button
          type="button"
          disabled={disabled || isInspecting}
          whileHover={disabled || isInspecting ? undefined : { scale: 1.015 }}
          whileTap={disabled || isInspecting ? undefined : { scale: 0.96 }}
          transition={SPRING_CONTROL}
          onClick={onInspect}
          style={{ boxShadow: "var(--shadow-card)" }}
          className="inline-flex h-9 shrink-0 items-center gap-2 rounded-[10px] border border-[var(--border-strong)] bg-[var(--surface-card-active)] pr-3 pl-3.5 text-[13px] font-medium text-[var(--text-primary)] transition-colors hover:bg-[var(--surface-card-hover)] disabled:opacity-45"
        >
          <span>{isInspecting ? "Analizando..." : "Inspeccionar"}</span>
          <kbd className="tabular-mono inline-flex h-5 items-center rounded-[5px] border border-[var(--border-hairline)] bg-[var(--surface-well)] px-1.5 text-[11px] text-[var(--text-secondary)]">
            Enter
          </kbd>
        </motion.button>
      </div>
    </div>
  );
}
