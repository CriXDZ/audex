import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createMockAudexClient } from "./mocks/audexClientMock";

const mockClient = createMockAudexClient();
vi.mock("../services/audexClient", () => ({
  audexClient: mockClient
}));

const { App } = await import("../App");

function stubPrefersLight(prefersLight: boolean) {
  window.matchMedia = vi.fn().mockImplementation((query: string) => ({
    matches: query === "(prefers-color-scheme: light)" ? prefersLight : false,
    media: query,
    onchange: null,
    addListener: vi.fn(),
    removeListener: vi.fn(),
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
    dispatchEvent: vi.fn()
  }));
}

describe("Sistema de tema Claro / Oscuro y persistencia", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    window.localStorage.clear();
    stubPrefersLight(false);
    mockClient.getDefaultDestination.mockResolvedValue("C:\\Users\\Test\\Downloads");
    mockClient.listFolderTracks.mockResolvedValue([]);
  });

  it("usa el esquema del sistema cuando no hay preferencia guardada", async () => {
    stubPrefersLight(true);
    render(<App />);

    await waitFor(() => {
      expect(document.documentElement.dataset.theme).toBe("light");
    });
    expect(document.documentElement.style.colorScheme).toBe("light");
    expect(screen.getByRole("button", { name: "Activar modo oscuro" })).toBeInTheDocument();
  });

  it("alterna entre modo oscuro y claro desde Titlebar y persiste en localStorage", async () => {
    const user = userEvent.setup();
    render(<App />);

    expect(document.documentElement.dataset.theme).toBe("dark");
    const toLightBtn = screen.getByRole("button", { name: "Activar modo claro" });
    await user.click(toLightBtn);

    expect(document.documentElement.dataset.theme).toBe("light");
    expect(document.documentElement.style.colorScheme).toBe("light");
    expect(window.localStorage.getItem("audex.theme")).toBe("light");

    const toDarkBtn = await screen.findByRole("button", { name: "Activar modo oscuro" });
    await user.click(toDarkBtn);

    expect(document.documentElement.dataset.theme).toBe("dark");
    expect(document.documentElement.style.colorScheme).toBe("dark");
    expect(window.localStorage.getItem("audex.theme")).toBe("dark");
  });

  it("prioriza el tema guardado en localStorage frente a prefers-color-scheme", async () => {
    stubPrefersLight(false);
    window.localStorage.setItem("audex.theme", "light");
    render(<App />);

    await waitFor(() => {
      expect(document.documentElement.dataset.theme).toBe("light");
    });
    expect(document.documentElement.style.colorScheme).toBe("light");
  });
});
