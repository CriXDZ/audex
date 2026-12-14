import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import audexIconUrl from "../assets/audex-icon.png";
import { AboutModal } from "../features/titlebar/AboutModal";
import { Titlebar } from "../features/titlebar/Titlebar";
import { useUpdater } from "../hooks/useUpdater";
import { UpdaterError, type AudexUpdate, type UpdateDownloadProgress } from "../services/updater";

const openRepositoryMock = vi.hoisted(() => vi.fn());
const checkForAppUpdateMock = vi.hoisted(() => vi.fn());
const relaunchForUpdateMock = vi.hoisted(() => vi.fn());

vi.mock("../features/titlebar/WindowControls", () => ({
  WindowControls: () => null
}));

vi.mock("../services/audexClient", () => ({
  audexClient: {
    openRepository: openRepositoryMock
  }
}));

vi.mock("../services/updater", async () => {
  const actual = await vi.importActual<typeof import("../services/updater")>("../services/updater");
  return {
    ...actual,
    checkForAppUpdate: checkForAppUpdateMock,
    relaunchForUpdate: relaunchForUpdateMock
  };
});

interface AboutModalHarnessProps {
  audioDownloadActive?: boolean;
  onClose?: () => void;
}

function AboutModalHarness({ audioDownloadActive = false, onClose }: AboutModalHarnessProps) {
  const [open, setOpen] = useState(false);
  const updater = useUpdater({ autoCheck: false });

  return (
    <>
      <Titlebar
        activeTab="url"
        downloadsCount={0}
        disabled={audioDownloadActive}
        theme="dark"
        onToggleTheme={vi.fn()}
        healthSeverity="ready"
        healthTooltip="Motor listo"
        windowActions={null}
        onSelectTab={vi.fn()}
        onOpenHealthModal={vi.fn()}
        onOpenAboutModal={() => setOpen(true)}
      />
      <AboutModal
        open={open}
        onClose={() => {
          setOpen(false);
          onClose?.();
        }}
        updater={updater}
        audioDownloadActive={audioDownloadActive}
      />
    </>
  );
}

async function openAboutModal() {
  fireEvent.click(screen.getByTitle("Acerca de Audex Studio"));
  expect(await screen.findByRole("dialog", { name: "Audex Studio" })).toBeInTheDocument();
}

function createUpdate(): AudexUpdate {
  return {
    version: "0.5.0",
    notes: "Mejoras de estabilidad y reproducción.",
    download: vi.fn(),
    install: vi.fn().mockResolvedValue(undefined)
  };
}

beforeEach(() => {
  openRepositoryMock.mockReset();
  checkForAppUpdateMock.mockReset();
  checkForAppUpdateMock.mockResolvedValue(null);
  relaunchForUpdateMock.mockReset();
  relaunchForUpdateMock.mockResolvedValue(undefined);
});

afterEach(cleanup);

describe("AboutModal", () => {
  it("abre desde el logo, presenta la identidad de Audex y cierra con Escape", async () => {
    render(<AboutModalHarness />);
    await openAboutModal();

    const officialIcon = screen.getByRole("img", { name: "Icono oficial de Audex Studio" });
    expect(officialIcon.getAttribute("src")).toBe(audexIconUrl);
    expect(screen.getByText("v0.4.3")).toBeTruthy();
    expect(screen.getByText("Creado por CriXDZ")).toBeTruthy();
    expect(screen.getByText(/Nació como una idea en la universidad/)).toBeTruthy();
    expect(screen.getByText("Apache License 2.0")).toBeTruthy();

    fireEvent.click(
      screen.getByRole("button", { name: "Abrir repositorio de Audex en GitHub" })
    );
    expect(openRepositoryMock).toHaveBeenCalledTimes(1);

    fireEvent.keyDown(window, { key: "Escape" });

    await waitFor(() => {
      expect(screen.queryByText("Creado por CriXDZ")).toBeNull();
    });
  });

  it("muestra la comprobación manual y confirma cuando Audex está al día", async () => {
    let resolveCheck!: (value: null) => void;
    checkForAppUpdateMock.mockImplementation(
      () =>
        new Promise<null>((resolve) => {
          resolveCheck = resolve;
        })
    );

    render(<AboutModalHarness />);
    await openAboutModal();
    fireEvent.click(screen.getByRole("button", { name: "Buscar actualizaciones" }));

    expect(screen.getByRole("button", { name: "Buscando…" })).toBeDisabled();

    await act(async () => {
      resolveCheck(null);
      await Promise.resolve();
    });

    expect(await screen.findByText("Ya tienes la última versión.")).toBeInTheDocument();
  });

  it("presenta una versión disponible, su progreso real y el reinicio final", async () => {
    const update = createUpdate();
    let emitProgress!: (progress: UpdateDownloadProgress) => void;
    let resolveDownload!: () => void;
    vi.mocked(update.download).mockImplementation(
      (onProgress) =>
        new Promise<void>((resolve) => {
          emitProgress = onProgress;
          resolveDownload = resolve;
        })
    );
    checkForAppUpdateMock.mockResolvedValue(update);

    render(<AboutModalHarness />);
    await openAboutModal();
    fireEvent.click(screen.getByRole("button", { name: "Buscar actualizaciones" }));

    expect(await screen.findByText("Nueva versión 0.5.0 disponible")).toBeInTheDocument();
    expect(screen.getByText(update.notes ?? "")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Descargar actualización" }));

    expect(screen.getByText("Descargando nueva versión…")).toBeInTheDocument();
    act(() => {
      emitProgress({ downloadedBytes: 50, totalBytes: 100, percent: 50 });
    });
    expect(screen.getByText("Descargando nueva versión… 50%")).toBeInTheDocument();
    expect(screen.getByRole("progressbar", { name: "Progreso de la actualización" })).toHaveAttribute(
      "aria-valuenow",
      "50"
    );

    await act(async () => {
      resolveDownload();
      await Promise.resolve();
    });

    const restartButton = await screen.findByRole("button", {
      name: "Reiniciar y actualizar"
    });
    expect(screen.getByText("Lista para instalar (v0.5.0)")).toBeInTheDocument();
    fireEvent.click(restartButton);
    expect(update.install).toHaveBeenCalledTimes(1);
    await waitFor(() => {
      expect(relaunchForUpdateMock).toHaveBeenCalledTimes(1);
    });
  });

  it("bloquea el reinicio y avisa mientras hay una descarga de audio activa", async () => {
    const update = createUpdate();
    vi.mocked(update.download).mockResolvedValue(undefined);
    checkForAppUpdateMock.mockResolvedValue(update);

    render(<AboutModalHarness audioDownloadActive />);
    await openAboutModal();
    fireEvent.click(screen.getByRole("button", { name: "Buscar actualizaciones" }));
    fireEvent.click(await screen.findByRole("button", { name: "Descargar actualización" }));

    const restartButton = await screen.findByRole("button", {
      name: "Reiniciar y actualizar"
    });
    expect(restartButton).toBeDisabled();
    expect(
      screen.getByText("Espera a que termine la descarga de audio para reiniciar.")
    ).toBeInTheDocument();

    fireEvent.click(restartButton);
    expect(update.install).not.toHaveBeenCalled();
    expect(relaunchForUpdateMock).not.toHaveBeenCalled();
  });

  it("serializa clics rápidos de comprobación, descarga e instalación", async () => {
    const update = createUpdate();
    let resolveCheck!: (value: AudexUpdate) => void;
    let resolveDownload!: () => void;
    let resolveInstall!: () => void;
    checkForAppUpdateMock.mockImplementation(
      () =>
        new Promise<AudexUpdate>((resolve) => {
          resolveCheck = resolve;
        })
    );
    vi.mocked(update.download).mockImplementation(
      () =>
        new Promise<void>((resolve) => {
          resolveDownload = resolve;
        })
    );
    vi.mocked(update.install).mockImplementation(
      () =>
        new Promise<void>((resolve) => {
          resolveInstall = resolve;
        })
    );

    render(<AboutModalHarness />);
    await openAboutModal();
    const checkButton = screen.getByRole("button", { name: "Buscar actualizaciones" });
    fireEvent.click(checkButton);
    fireEvent.click(checkButton);
    fireEvent.click(checkButton);
    expect(checkForAppUpdateMock).toHaveBeenCalledTimes(1);

    await act(async () => {
      resolveCheck(update);
      await Promise.resolve();
    });
    const downloadButton = await screen.findByRole("button", {
      name: "Descargar actualización"
    });
    fireEvent.click(downloadButton);
    fireEvent.click(downloadButton);
    fireEvent.click(downloadButton);
    expect(update.download).toHaveBeenCalledTimes(1);

    await act(async () => {
      resolveDownload();
      await Promise.resolve();
    });
    const restartButton = await screen.findByRole("button", {
      name: "Reiniciar y actualizar"
    });
    fireEvent.click(restartButton);
    fireEvent.click(restartButton);
    fireEvent.click(restartButton);
    expect(update.install).toHaveBeenCalledTimes(1);
    expect(relaunchForUpdateMock).not.toHaveBeenCalled();

    await act(async () => {
      resolveInstall();
      await Promise.resolve();
    });
    await waitFor(() => {
      expect(relaunchForUpdateMock).toHaveBeenCalledTimes(1);
    });
  });

  it("recupera comprobación y descarga tras errores de red sin jerga técnica", async () => {
    const update = createUpdate();
    checkForAppUpdateMock
      .mockRejectedValueOnce(new Error("network fetch failed"))
      .mockResolvedValueOnce(update);
    vi.mocked(update.download)
      .mockRejectedValueOnce(new Error("network connection lost"))
      .mockResolvedValueOnce(undefined);

    render(<AboutModalHarness />);
    await openAboutModal();
    fireEvent.click(screen.getByRole("button", { name: "Buscar actualizaciones" }));

    const checkError = await screen.findByText(
      "No se pudo comprobar la actualización. Inténtalo de nuevo."
    );
    expect(checkError.textContent).not.toMatch(/network|fetch|updater|IPC|endpoint/i);
    fireEvent.click(screen.getByRole("button", { name: "Buscar actualizaciones" }));
    expect(await screen.findByText("Nueva versión 0.5.0 disponible")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Descargar actualización" }));
    const downloadError = await screen.findByText(
      "No se pudo descargar la actualización. Inténtalo de nuevo."
    );
    expect(downloadError.textContent).not.toMatch(/network|fetch|updater|IPC|endpoint/i);
    expect(screen.queryByRole("button", { name: "Descargando…" })).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Reintentar descarga" }));
    expect(await screen.findByText("Lista para instalar (v0.5.0)")).toBeInTheDocument();
    expect(checkForAppUpdateMock).toHaveBeenCalledTimes(2);
    expect(update.download).toHaveBeenCalledTimes(2);
  });

  it("actualiza la guardia de audio al iniciar y terminar una descarga", async () => {
    const update = createUpdate();
    vi.mocked(update.download).mockResolvedValue(undefined);
    checkForAppUpdateMock.mockResolvedValue(update);

    const view = render(<AboutModalHarness />);
    await openAboutModal();
    fireEvent.click(screen.getByRole("button", { name: "Buscar actualizaciones" }));
    fireEvent.click(await screen.findByRole("button", { name: "Descargar actualización" }));
    const restartButton = await screen.findByRole("button", {
      name: "Reiniciar y actualizar"
    });
    expect(restartButton).toBeEnabled();

    view.rerender(<AboutModalHarness audioDownloadActive />);
    expect(restartButton).toBeDisabled();
    expect(
      screen.getByText("Espera a que termine la descarga de audio para reiniciar.")
    ).toBeInTheDocument();
    fireEvent.click(restartButton);
    expect(update.install).not.toHaveBeenCalled();
    expect(relaunchForUpdateMock).not.toHaveBeenCalled();

    view.rerender(<AboutModalHarness />);
    expect(restartButton).toBeEnabled();
    fireEvent.click(restartButton);
    expect(update.install).toHaveBeenCalledTimes(1);
    await waitFor(() => {
      expect(relaunchForUpdateMock).toHaveBeenCalledTimes(1);
    });
  });

  it("conserva una comprobación en curso al cerrar y reabrir sin duplicarla", async () => {
    const update = createUpdate();
    let resolveCheck!: (value: AudexUpdate) => void;
    checkForAppUpdateMock.mockImplementation(
      () =>
        new Promise<AudexUpdate>((resolve) => {
          resolveCheck = resolve;
        })
    );

    render(<AboutModalHarness />);
    await openAboutModal();
    fireEvent.click(screen.getByRole("button", { name: "Buscar actualizaciones" }));
    fireEvent.click(screen.getByRole("button", { name: "Cerrar ventana" }));
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: "Audex Studio" })).not.toBeInTheDocument();
    });

    await act(async () => {
      resolveCheck(update);
      await Promise.resolve();
    });
    await openAboutModal();

    expect(screen.getByText("Nueva versión 0.5.0 disponible")).toBeInTheDocument();
    expect(checkForAppUpdateMock).toHaveBeenCalledTimes(1);
  });

  it("conserva progreso y listeners al cerrar y reabrir durante la descarga", async () => {
    const update = createUpdate();
    const onClose = vi.fn();
    let emitProgress!: (progress: UpdateDownloadProgress) => void;
    let resolveDownload!: () => void;
    vi.mocked(update.download).mockImplementation(
      (onProgress) =>
        new Promise<void>((resolve) => {
          emitProgress = onProgress;
          resolveDownload = resolve;
        })
    );
    checkForAppUpdateMock.mockResolvedValue(update);

    render(<AboutModalHarness onClose={onClose} />);
    await openAboutModal();
    fireEvent.click(screen.getByRole("button", { name: "Buscar actualizaciones" }));
    fireEvent.click(await screen.findByRole("button", { name: "Descargar actualización" }));
    act(() => {
      emitProgress({ downloadedBytes: 35, totalBytes: 100, percent: 35 });
    });
    expect(screen.getByText("Descargando nueva versión… 35%")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Cerrar ventana" }));
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: "Audex Studio" })).not.toBeInTheDocument();
    });
    expect(onClose).toHaveBeenCalledTimes(1);

    act(() => {
      emitProgress({ downloadedBytes: 70, totalBytes: 100, percent: 70 });
    });
    await openAboutModal();
    expect(screen.getByText("Descargando nueva versión… 70%")).toBeInTheDocument();
    expect(update.download).toHaveBeenCalledTimes(1);

    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: "Audex Studio" })).not.toBeInTheDocument();
    });
    expect(onClose).toHaveBeenCalledTimes(2);

    await act(async () => {
      resolveDownload();
      await Promise.resolve();
    });
    await openAboutModal();
    expect(screen.getByText("Lista para instalar (v0.5.0)")).toBeInTheDocument();
    expect(update.download).toHaveBeenCalledTimes(1);
  });

  it("muestra mensajes humanos diferenciados para sin publicaciones y sin conexión", async () => {
    checkForAppUpdateMock
      .mockRejectedValueOnce(
        new UpdaterError(
          "noReleasePublished",
          "Aún no hay publicaciones de actualización disponibles."
        )
      )
      .mockRejectedValueOnce(
        new UpdaterError(
          "offline",
          "Sin conexión a internet. Comprueba tu red e inténtalo de nuevo."
        )
      );

    render(<AboutModalHarness />);
    await openAboutModal();

    fireEvent.click(screen.getByRole("button", { name: "Buscar actualizaciones" }));
    const noReleaseMsg = await screen.findByText(
      "Aún no hay publicaciones de actualización disponibles."
    );
    expect(noReleaseMsg.textContent).not.toMatch(/404|JSON|MSI|WiX|endpoint/i);

    fireEvent.click(screen.getByRole("button", { name: "Buscar actualizaciones" }));
    const offlineMsg = await screen.findByText(
      "Sin conexión a internet. Comprueba tu red e inténtalo de nuevo."
    );
    expect(offlineMsg.textContent).not.toMatch(/404|JSON|MSI|WiX|endpoint/i);
  });

  it("muestra progreso indeterminado y MiB descargados cuando no se conoce el tamaño total", async () => {
    const update = createUpdate();
    let emitProgress!: (progress: UpdateDownloadProgress) => void;
    vi.mocked(update.download).mockImplementation(
      (onProgress) =>
        new Promise<void>(() => {
          emitProgress = onProgress;
        })
    );
    checkForAppUpdateMock.mockResolvedValue(update);

    render(<AboutModalHarness />);
    await openAboutModal();
    fireEvent.click(screen.getByRole("button", { name: "Buscar actualizaciones" }));
    fireEvent.click(await screen.findByRole("button", { name: "Descargar actualización" }));

    act(() => {
      emitProgress({ downloadedBytes: 2_621_440, totalBytes: null, percent: null });
    });

    expect(screen.getByText("Descargando nueva versión…")).toBeInTheDocument();
    expect(screen.getByText("2.50 MiB")).toBeInTheDocument();
    const progressbar = screen.getByRole("progressbar", { name: "Progreso de la actualización" });
    expect(progressbar).not.toHaveAttribute("aria-valuenow");
  });

  it("reemplaza notas técnicas o vacías por un mensaje humano amigable", async () => {
    checkForAppUpdateMock.mockResolvedValue({
      ...createUpdate(),
      notes: "Instaladores de Audex Studio y artefactos para actualizaciones automáticas."
    });

    render(<AboutModalHarness />);
    await openAboutModal();
    fireEvent.click(screen.getByRole("button", { name: "Buscar actualizaciones" }));

    expect(await screen.findByText("Nueva versión 0.5.0 disponible")).toBeInTheDocument();
    expect(
      screen.getByText("Incluye mejoras de estabilidad y experiencia en Audex Studio.")
    ).toBeInTheDocument();
    expect(screen.queryByText(/artefactos/i)).not.toBeInTheDocument();
  });

  it("atrapa el foco con Tab / Shift+Tab y restaura el foco al cerrar con Escape", async () => {
    const user = userEvent.setup();
    render(<AboutModalHarness />);

    const trigger = screen.getByTitle("Acerca de Audex Studio");
    trigger.focus();
    await user.click(trigger);

    const dialog = await screen.findByRole("dialog", { name: "Audex Studio" });
    await waitFor(() => {
      expect(dialog.contains(document.activeElement)).toBe(true);
    });

    const githubBtn = screen.getByRole("button", { name: "Abrir repositorio de Audex en GitHub" });
    const closeBtn = screen.getByRole("button", { name: "Cerrar ventana" });

    githubBtn.focus();
    fireEvent.keyDown(window, { key: "Tab" });
    expect(document.activeElement).toBe(closeBtn);

    fireEvent.keyDown(window, { key: "Tab", shiftKey: true });
    expect(document.activeElement).toBe(githubBtn);

    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: "Audex Studio" })).not.toBeInTheDocument();
    });
    expect(document.activeElement).toBe(trigger);
  });
});
