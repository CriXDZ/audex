import { motion } from "motion/react";
import { useEffect, useState } from "react";
import { HiMinus, HiOutlineSquare2Stack, HiOutlineStop, HiXMark } from "react-icons/hi2";
import { SPRING_CONTROL } from "../../lib/motion";
import type { WindowStateActions } from "../../services/contracts";

interface WindowControlsProps {
  actions: WindowStateActions | null;
}

export function WindowControls({ actions }: WindowControlsProps) {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    if (!actions) return;
    let active = true;
    const sync = () => {
      void actions
        .isMaximized()
        .then((val) => {
          if (active) setMaximized(val);
        })
        .catch(() => undefined);
    };
    sync();

    let unlisten: (() => void) | undefined;
    void actions
      .onResize(sync)
      .then((fn) => {
        if (active) {
          unlisten = fn;
        } else {
          fn();
        }
      })
      .catch(() => undefined);

    return () => {
      active = false;
      unlisten?.();
    };
  }, [actions]);

  return (
    <div className="inline-flex items-center gap-1" aria-label="Controles de ventana">
      <motion.button
        type="button"
        aria-label="Minimizar"
        title="Minimizar"
        whileTap={{ scale: 0.94 }}
        transition={SPRING_CONTROL}
        onClick={() => void actions?.minimize().catch(() => undefined)}
        className="inline-flex h-[26px] w-[34px] items-center justify-center rounded-[7px] text-[var(--text-secondary)] transition-colors hover:bg-[var(--surface-card-hover)] hover:text-[var(--text-primary)]"
      >
        <HiMinus className="h-3.5 w-3.5" />
      </motion.button>

      <motion.button
        type="button"
        aria-label={maximized ? "Restaurar" : "Maximizar"}
        title={maximized ? "Restaurar" : "Maximizar"}
        whileTap={{ scale: 0.94 }}
        transition={SPRING_CONTROL}
        onClick={() => {
          void actions
            ?.toggleMaximize()
            .then(() => actions.isMaximized().then(setMaximized))
            .catch(() => undefined);
        }}
        className="inline-flex h-[26px] w-[34px] items-center justify-center rounded-[7px] text-[var(--text-secondary)] transition-colors hover:bg-[var(--surface-card-hover)] hover:text-[var(--text-primary)]"
      >
        {maximized ? (
          <HiOutlineSquare2Stack className="h-3.5 w-3.5" />
        ) : (
          <HiOutlineStop className="h-3.5 w-3.5" />
        )}
      </motion.button>

      <motion.button
        type="button"
        aria-label="Cerrar"
        title="Cerrar"
        whileTap={{ scale: 0.94 }}
        transition={SPRING_CONTROL}
        onClick={() => void actions?.close().catch(() => undefined)}
        className="inline-flex h-[26px] w-[34px] items-center justify-center rounded-[7px] text-[var(--text-secondary)] transition-colors hover:bg-[#ff453a]/90 hover:text-white"
      >
        <HiXMark className="h-3.5 w-3.5" />
      </motion.button>
    </div>
  );
}
