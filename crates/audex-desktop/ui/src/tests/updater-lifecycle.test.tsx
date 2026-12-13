import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useUpdater } from "../hooks/useUpdater";
import type { AudexUpdate } from "../services/updater";

const checkForAppUpdateMock = vi.hoisted(() => vi.fn());
const relaunchForUpdateMock = vi.hoisted(() => vi.fn());

vi.mock("../services/updater", () => ({
  checkForAppUpdate: checkForAppUpdateMock,
  relaunchForUpdate: relaunchForUpdateMock
}));

function createUpdate(): AudexUpdate {
  return {
    version: "0.5.0",
    notes: null,
    download: vi.fn().mockResolvedValue(undefined),
    install: vi.fn().mockResolvedValue(undefined),
    close: vi.fn().mockResolvedValue(undefined)
  };
}

beforeEach(() => {
  checkForAppUpdateMock.mockReset();
  checkForAppUpdateMock.mockResolvedValue(null);
  relaunchForUpdateMock.mockReset();
});

describe("useUpdater: temporizador y desmontaje", () => {
  it("no duplica la comprobación entre renders y silencia un fallo offline", async () => {
    vi.useFakeTimers();
    checkForAppUpdateMock.mockRejectedValue(new Error("offline"));
    const onUpdateAvailable = vi.fn();
    const { result, rerender } = renderHook(
      ({ callback }) => useUpdater({ onUpdateAvailable: callback }),
      { initialProps: { callback: onUpdateAvailable } }
    );

    rerender({ callback: onUpdateAvailable });
    rerender({ callback: onUpdateAvailable });
    act(() => {
      vi.advanceTimersByTime(2499);
    });
    expect(checkForAppUpdateMock).not.toHaveBeenCalled();

    await act(async () => {
      await vi.advanceTimersByTimeAsync(1);
    });

    expect(checkForAppUpdateMock).toHaveBeenCalledTimes(1);
    expect(onUpdateAvailable).not.toHaveBeenCalled();
    expect(result.current.status).toBe("idle");
    expect(result.current.errorMessage).toBeNull();
  });

  it("cancela la comprobación si se desmonta antes de 2.5 segundos", async () => {
    vi.useFakeTimers();
    const { unmount } = renderHook(() => useUpdater());

    unmount();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(3000);
    });

    expect(checkForAppUpdateMock).not.toHaveBeenCalled();
  });

  it("no emite un aviso si la comprobación termina después del desmontaje", async () => {
    vi.useFakeTimers();
    let resolveCheck!: (update: AudexUpdate) => void;
    checkForAppUpdateMock.mockImplementation(
      () =>
        new Promise<AudexUpdate>((resolve) => {
          resolveCheck = resolve;
        })
    );
    const onUpdateAvailable = vi.fn();
    const { unmount } = renderHook(() => useUpdater({ onUpdateAvailable }));

    await act(async () => {
      await vi.advanceTimersByTimeAsync(2500);
    });
    expect(checkForAppUpdateMock).toHaveBeenCalledTimes(1);

    unmount();
    await act(async () => {
      resolveCheck(createUpdate());
      await Promise.resolve();
    });

    expect(onUpdateAvailable).not.toHaveBeenCalled();
  });

  it("evita auto-check duplicado si hubo comprobación manual temprana y libera close() al desmontar", async () => {
    vi.useFakeTimers();
    const update = createUpdate();
    checkForAppUpdateMock.mockResolvedValue(update);
    const { result, unmount } = renderHook(() => useUpdater({ autoCheck: true }));

    await act(async () => {
      await result.current.checkForUpdates();
    });
    expect(checkForAppUpdateMock).toHaveBeenCalledTimes(1);

    await act(async () => {
      await vi.advanceTimersByTimeAsync(3000);
    });
    expect(checkForAppUpdateMock).toHaveBeenCalledTimes(1);

    unmount();
    expect(update.close).toHaveBeenCalledTimes(1);
  });

  it("bloquea restartWithUpdate en la capa de hook mientras audioDownloadActive es true", async () => {
    const update = createUpdate();
    checkForAppUpdateMock.mockResolvedValue(update);
    const onUpdateReady = vi.fn();

    const { result, rerender } = renderHook(
      ({ audioDownloadActive }) =>
        useUpdater({ autoCheck: false, audioDownloadActive, onUpdateReady }),
      { initialProps: { audioDownloadActive: true } }
    );

    await act(async () => {
      await result.current.checkForUpdates();
    });
    await act(async () => {
      await result.current.downloadUpdate();
    });
    expect(result.current.status).toBe("ready");
    expect(onUpdateReady).toHaveBeenCalledWith(update);

    await act(async () => {
      await result.current.restartWithUpdate();
    });
    expect(update.install).not.toHaveBeenCalled();
    expect(relaunchForUpdateMock).not.toHaveBeenCalled();

    rerender({ audioDownloadActive: false });
    await act(async () => {
      await result.current.restartWithUpdate();
    });
    expect(update.install).toHaveBeenCalledTimes(1);
    expect(relaunchForUpdateMock).toHaveBeenCalledTimes(1);
  });
});
