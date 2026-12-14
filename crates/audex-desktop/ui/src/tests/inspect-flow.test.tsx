import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { TrackPreview } from "../features/stage/TrackPreview";
import { createMockAudexClient, SAMPLE_INSPECTED } from "./mocks/audexClientMock";

const mockClient = createMockAudexClient();
vi.mock("../services/audexClient", () => ({
  audexClient: mockClient
}));

const { App } = await import("../App");

describe("Flujo de inspeccion de enlaces y manejo de errores humanos", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockClient.getDefaultDestination.mockResolvedValue("C:\\Users\\Test\\Downloads");
    mockClient.listFolderTracks.mockResolvedValue([]);
    mockClient.inspectSource.mockResolvedValue(SAMPLE_INSPECTED);
  });

  it("muestra aviso humano si se intenta inspeccionar vacio", async () => {
    const user = userEvent.setup();
    render(<App />);

    await user.click(screen.getByRole("button", { name: /Inspeccionar/i }));

    expect(
      await screen.findByText("Pega un enlace o selecciona un archivo primero.")
    ).toBeInTheDocument();
    expect(mockClient.inspectSource).not.toHaveBeenCalled();
  });

  it("inspecciona con Enter y limpia la vista previa al editar el texto o cambiar de origen", async () => {
    const user = userEvent.setup();
    render(<App />);

    const input = screen.getByPlaceholderText(/Pega un enlace/i);
    await user.type(input, "https://example.com/media/audio-sample{Enter}");

    expect(await screen.findByText("Estudio Acústico")).toBeInTheDocument();
    expect(screen.getByText("Archivo Sonoro")).toBeInTheDocument();
    expect(mockClient.inspectSource).toHaveBeenCalledWith(
      "url",
      "https://example.com/media/audio-sample"
    );

    await user.type(input, "x");
    await waitFor(() => {
      expect(screen.queryByText("Estudio Acústico")).not.toBeInTheDocument();
    });
    expect(screen.getByText("Tu música en calidad de estudio")).toBeInTheDocument();
  });

  it("muestra errores humanos devueltos por el servicio y permite cerrarlos", async () => {
    mockClient.inspectSource.mockRejectedValueOnce({
      headline: "Error temporal",
      summary: "El sitio limitó las peticiones temporalmente.",
      remediation: "Espera unos segundos y vuelve a intentarlo.",
      retryable: true
    });

    const user = userEvent.setup();
    render(<App />);

    const input = screen.getByPlaceholderText(/Pega un enlace/i);
    await user.type(input, "https://example.com/media/unavailable-sample{Enter}");

    expect(await screen.findByText("El sitio limitó las peticiones temporalmente.")).toBeInTheDocument();
    expect(screen.getByText("Puedes reintentar")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Cerrar aviso" }));
    await waitFor(() => {
      expect(
        screen.queryByText("El sitio limitó las peticiones temporalmente.")
      ).not.toBeInTheDocument();
    });
  });

  it("muestra inmediatamente la portada incrustada (data:image) en TrackPreview y activa el halo", async () => {
    const dataUrl = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJ";
    const onResolvedCover = vi.fn();

    render(
      <TrackPreview
        track={{
          ...SAMPLE_INSPECTED,
          title: "Archivo Opus Local",
          coverCandidates: [dataUrl]
        }}
        canDirectCopy={true}
        outputFormat="Opus"
        onResolvedCover={onResolvedCover}
      />
    );

    const coverImg = screen.getByAltText("Portada de la pista");
    expect(coverImg).toHaveAttribute("src", dataUrl);
    expect(coverImg).not.toHaveClass("hidden");
    expect(coverImg).toHaveClass("opacity-100");
    await waitFor(() => {
      expect(onResolvedCover).toHaveBeenCalledWith(dataUrl);
    });
  });
});
