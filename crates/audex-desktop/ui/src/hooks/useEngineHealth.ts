import { useCallback, useEffect, useState } from "react";
import { audexClient } from "../services/audexClient";
import type { RepairUpdate, SystemHealth } from "../services/contracts";

export function useEngineHealth() {
  const [health, setHealth] = useState<SystemHealth | null>(null);
  const [isOpen, setIsOpen] = useState(false);
  const [isChecking, setIsChecking] = useState(true);
  const [isRepairing, setIsRepairing] = useState(false);
  const [repairUpdate, setRepairUpdate] = useState<RepairUpdate | null>(null);

  const refresh = useCallback(async () => {
    setIsChecking(true);
    try {
      const next = await audexClient.checkSystemHealth();
      setHealth(next);
    } catch {
      setHealth({
        severity: "missing",
        statusTooltip: "Estado del motor: No se pudo comprobar",
        summary: "No se pudo comprobar el estado del motor.",
        items: [],
        canAutoRepair: false,
        plainSummaryText: "No se pudo comprobar el estado del motor."
      });
    } finally {
      setIsChecking(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const openModal = useCallback(() => setIsOpen(true), []);
  const closeModal = useCallback(() => {
    setIsOpen(false);
    if (!isRepairing) {
      setRepairUpdate(null);
    }
  }, [isRepairing]);

  const repair = useCallback(async () => {
    if (isRepairing) return;
    setIsRepairing(true);
    setRepairUpdate({
      stageLabel: "Descargando componentes faltantes...",
      percent: 0,
      metricLabel: "0%"
    });
    try {
      const updated = await audexClient.repairSystem((evt) => setRepairUpdate(evt));
      setHealth(updated);
    } finally {
      setIsRepairing(false);
    }
  }, [isRepairing]);

  return {
    health,
    isOpen,
    isChecking,
    isRepairing,
    repairUpdate,
    openModal,
    closeModal,
    refresh,
    repair
  };
}
