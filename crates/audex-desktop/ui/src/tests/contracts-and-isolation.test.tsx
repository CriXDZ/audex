import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createMockAudexClient, SAMPLE_INSPECTED } from "./mocks/audexClientMock";

const mockClient = createMockAudexClient();
vi.mock("../services/audexClient", () => ({
  audexClient: mockClient
}));

const { App } = await import("../App");

describe("Contratos humanos, carpeta Downloads por defecto y etiqueta Directo", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockClient.getDefaultDestination.mockResolvedValue("C:\\Users\\Test\\Downloads");
    mockClient.listFolderTracks.mockResolvedValue([]);
    mockClient.isDirectCopyAvailable.mockResolvedValue(true);
    mockClient.inspectSource.mockResolvedValue(SAMPLE_INSPECTED);
  });

  it("usa la carpeta Downloads del sistema por defecto cuando no hay ruta guardada", async () => {
    render(<App />);

    await waitFor(() => {
      expect(mockClient.getDefaultDestination).toHaveBeenCalledTimes(1);
    });

    const destButton = screen.getByRole("button", { name: /Test\\Downloads/i });
    expect(destButton).toBeInTheDocument();
  });

  it("no filtra jerga tecnica en la UI y muestra el chip discreto Directo con su tooltip", async () => {
    const user = userEvent.setup();
    render(<App />);

    await waitFor(() => expect(mockClient.checkSystemHealth).toHaveBeenCalled());

    const input = screen.getByPlaceholderText(/Pega un enlace/i);
    await user.type(input, "https://example.com/media/audio-sample");
    await user.click(screen.getByRole("button", { name: /Inspeccionar/i }));

    const directChip = await screen.findByTitle("Copia directa sin pérdida");
    expect(directChip).toHaveTextContent("Directo");

    await user.click(screen.getByRole("button", { name: /Estado del motor/i }));
    const audioItems = await screen.findAllByText("Procesador de audio");
    expect(audioItems.length).toBeGreaterThan(0);
    expect(screen.getAllByText("Extractor web").length).toBeGreaterThan(0);

    const bodyText = document.body.textContent ?? "";
    expect(bodyText).not.toMatch(/\bffmpeg\b/i);
    expect(bodyText).not.toMatch(/\byt-dlp\b/i);
    expect(bodyText).not.toMatch(/Smart Remux/i);
    expect(bodyText).not.toMatch(/\bIPC\b/);
  });
});
