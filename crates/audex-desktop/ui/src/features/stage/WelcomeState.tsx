import { motion } from "motion/react";
import { SPRING_STAGE } from "../../lib/motion";

interface WelcomeStateProps {
  isDraggingFile: boolean;
}

const WAVE_BARS = [
  6, 12, 16, 8, 18, 10, 20, 14, 8, 16, 22, 12, 18, 10, 20, 14, 8, 18, 12, 20, 14, 10, 16, 8, 14,
  10, 6, 4
];

export function WelcomeState({ isDraggingFile }: WelcomeStateProps) {
  return (
    <motion.div
      initial={{ opacity: 0, y: 8, scale: 0.97 }}
      animate={{ opacity: 1, y: 0, scale: isDraggingFile ? 1.01 : 1 }}
      exit={{ opacity: 0, y: -6, scale: 0.97, pointerEvents: "none" }}
      transition={SPRING_STAGE}
      className={`group relative flex w-full max-w-[520px] flex-col items-center overflow-hidden rounded-[24px] border border-dashed px-8 py-10 text-center transition-colors duration-200 ${
        isDraggingFile
          ? "border-[#ff5a1f]/60 bg-[#ff5a1f]/[0.07]"
          : "border-[var(--border-hairline)] bg-[var(--surface-card)]"
      }`}
    >
      <div
        aria-hidden="true"
        style={{ background: "var(--halo-ambient)" }}
        className={`pointer-events-none absolute -top-12 h-44 w-72 rounded-full blur-2xl transition-opacity duration-300 ${
          isDraggingFile ? "opacity-95" : "opacity-55 group-hover:opacity-85"
        }`}
      />

      <svg
        className="relative z-1 mb-3.5 h-[52px] w-[52px] text-[var(--text-primary)] opacity-42"
        viewBox="0 0 28 28"
        fill="none"
        aria-hidden="true"
      >
        <path d="M14 4L5.5 23h4.1l1.7-4.1h5.4l1.7 4.1h4.1L14 4z" fill="currentColor" />
        <rect
          x="12.1"
          y="11"
          width="3.8"
          height="4.8"
          rx="1"
          style={{ fill: "var(--surface-cutout)" }}
        />
        <rect x="9.5" y="19.6" width="2.2" height="3.4" rx="0.8" fill="#FF5A1F" />
        <rect x="12.9" y="17.8" width="2.2" height="5.2" rx="0.8" fill="#FF5A1F" />
        <rect x="16.3" y="19.6" width="2.2" height="3.4" rx="0.8" fill="#FF5A1F" />
      </svg>

      <div
        aria-hidden="true"
        className="relative z-1 mb-[18px] flex h-6 items-center gap-[4.5px] opacity-18"
      >
        {WAVE_BARS.map((h, idx) => (
          <span
            key={idx}
            className="w-[2.5px] rounded-full bg-[var(--text-primary)]"
            style={{ height: `${h}px` }}
          />
        ))}
      </div>

      <h1 className="relative z-1 mt-0 mb-2 text-[clamp(20px,2.2vw,24px)] font-semibold leading-[1.2] tracking-[-0.025em] text-[var(--text-primary)]">
        Tu música en calidad de estudio
      </h1>
      <p className="relative z-1 m-0 text-[13.5px] leading-[1.5] text-[var(--text-secondary)]">
        Pega un enlace o suelta un archivo. Verás portada, formato real y duración antes de guardar.
      </p>
      <p className="tabular-mono relative z-1 mt-3.5 mb-0 text-[11px] tracking-[0.04em] text-[var(--text-tertiary)]">
        MP3 · M4A · OPUS · FLAC · WAV · MP4 · MKV
      </p>
    </motion.div>
  );
}
