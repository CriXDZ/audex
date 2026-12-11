import { AnimatePresence, motion } from "motion/react";
import { PiGearSixBold, PiMoonStarsBold, PiSunBold } from "react-icons/pi";
import { SegmentedControl } from "../../components/ui/SegmentedControl";
import type { ThemeMode } from "../../hooks/useTheme";
import { SPRING_CONTROL } from "../../lib/motion";
import type { ActiveTab, HealthSeverity, WindowStateActions } from "../../services/contracts";
import { WindowControls } from "./WindowControls";

interface TitlebarProps {
  activeTab: ActiveTab;
  downloadsCount: number;
  disabled: boolean;
  theme: ThemeMode;
  onToggleTheme: () => void;
  healthSeverity: HealthSeverity | "checking";
  healthTooltip: string;
  windowActions: WindowStateActions | null;
  onSelectTab: (tab: ActiveTab) => void;
  onOpenHealthModal: () => void;
}

const DOT_COLOR: Record<HealthSeverity | "checking", string> = {
  checking: "bg-[var(--text-tertiary)] animate-pulse",
  ready:
    "bg-[#30d158] shadow-[0_0_0_2px_var(--dot-ring),0_0_8px_rgba(48,209,88,0.55)]",
  attention:
    "bg-[#ffd60a] shadow-[0_0_0_2px_var(--dot-ring),0_0_8px_rgba(255,214,10,0.45)]",
  missing:
    "bg-[#ff453a] shadow-[0_0_0_2px_var(--dot-ring),0_0_8px_rgba(255,69,58,0.5)]"
};

export function Titlebar({
  activeTab,
  downloadsCount,
  disabled,
  theme,
  onToggleTheme,
  healthSeverity,
  healthTooltip,
  windowActions,
  onSelectTab,
  onOpenHealthModal
}: TitlebarProps) {
  const themeLabel = theme === "dark" ? "Activar modo claro" : "Activar modo oscuro";

  return (
    <header
      data-tauri-drag-region=""
      className="glass-surface relative z-20 grid h-[46px] grid-cols-[1fr_auto_1fr] items-center border-b border-[var(--border-hairline)] bg-[var(--surface-titlebar)] pr-2.5 pl-4 backdrop-blur-xl backdrop-saturate-140 transition-colors duration-200"
    >
      <div
        data-tauri-drag-region=""
        className="flex min-w-0 items-center gap-2.5 justify-self-start text-[var(--text-primary)]"
      >
        <svg
          className="pointer-events-none h-5 w-5 shrink-0"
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
        <span className="pointer-events-none whitespace-nowrap text-[13px] font-semibold tracking-[-0.01em] text-[var(--text-primary)]">
          Audex Studio
        </span>
      </div>

      <SegmentedControl
        layoutGroupId="titlebar-tabs"
        variant="titlebar"
        role="tablist"
        ariaLabel="Vista activa"
        value={activeTab}
        disabled={disabled}
        onChange={onSelectTab}
        options={[
          { value: "url", label: "Enlace web" },
          { value: "localFile", label: "Archivo local" },
          { value: "downloads", label: "Descargas", badge: downloadsCount }
        ]}
      />

      <div
        data-tauri-drag-region=""
        className="flex items-center gap-2 justify-self-end"
      >
        <motion.button
          type="button"
          onClick={onToggleTheme}
          title={themeLabel}
          aria-label={themeLabel}
          whileHover={{ scale: 1.04 }}
          whileTap={{ scale: 0.94 }}
          transition={SPRING_CONTROL}
          className="relative inline-flex h-8 w-8 items-center justify-center overflow-hidden rounded-lg border border-[var(--border-hairline)] bg-[var(--surface-card)] text-[var(--text-secondary)] transition-colors hover:bg-[var(--surface-card-hover)] hover:text-[var(--text-primary)]"
        >
          <AnimatePresence mode="wait" initial={false}>
            {theme === "dark" ? (
              <motion.span
                key="sun"
                initial={{ opacity: 0, rotate: -24, scale: 0.8 }}
                animate={{ opacity: 1, rotate: 0, scale: 1 }}
                exit={{ opacity: 0, rotate: 24, scale: 0.8 }}
                transition={SPRING_CONTROL}
                className="inline-flex"
              >
                <PiSunBold className="h-[17px] w-[17px]" />
              </motion.span>
            ) : (
              <motion.span
                key="moon"
                initial={{ opacity: 0, rotate: 24, scale: 0.8 }}
                animate={{ opacity: 1, rotate: 0, scale: 1 }}
                exit={{ opacity: 0, rotate: -24, scale: 0.8 }}
                transition={SPRING_CONTROL}
                className="inline-flex"
              >
                <PiMoonStarsBold className="h-[16.5px] w-[16.5px]" />
              </motion.span>
            )}
          </AnimatePresence>
        </motion.button>

        <motion.button
          type="button"
          onClick={onOpenHealthModal}
          title={healthTooltip}
          aria-label={healthTooltip}
          whileHover={{ scale: 1.04 }}
          whileTap={{ scale: 0.94 }}
          transition={SPRING_CONTROL}
          className="relative inline-flex h-8 w-8 items-center justify-center rounded-lg border border-[var(--border-hairline)] bg-[var(--surface-card)] text-[var(--text-secondary)] transition-colors hover:bg-[var(--surface-card-hover)] hover:text-[var(--text-primary)]"
        >
          <PiGearSixBold className="h-[17px] w-[17px]" />
          <span
            aria-hidden="true"
            className={`absolute top-[5px] right-[5px] h-[6.5px] w-[6.5px] rounded-full ${DOT_COLOR[healthSeverity]}`}
          />
        </motion.button>

        <WindowControls actions={windowActions} />
      </div>
    </header>
  );
}
