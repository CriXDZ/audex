import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  createMockAudexClient,
  SAMPLE_FOLDER_TRACKS
} from "./mocks/audexClientMock";

const mockClient = createMockAudexClient();
vi.mock("../services/audexClient", () => ({
  audexClient: mockClient
}));

const { App } = await import("../App");

describe("MiniPlayer: transporte, recorrido de carpeta, scrubber y volumen", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockClient.getDefaultDestination.mockResolvedValue("C:\\Users\\Test\\Downloads");
    mockClient.listFolderTracks.mockResolvedValue(SAMPLE_FOLDER_TRACKS);
  });

  it("reproduce, pausa, avanza/retrocede por la carpeta y ajusta volumen y posicion", async () => {
    const user = userEvent.setup();
    render(<App />);

    const player = await screen.findByTestId("mini-player");
    expect(player).toHaveTextContent("Estudio Acústico");
    expect(player).toHaveTextContent("1 / 2");

    await user.click(screen.getByRole("button", { name: "Reproducir" }));
    expect(screen.getByRole("button", { name: "Pausar" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Siguiente" }));
    expect(player).toHaveTextContent("Sesión Instrumental");
    expect(player).toHaveTextContent("2 / 2");

    await user.click(screen.getByRole("button", { name: "Anterior" }));
    expect(player).toHaveTextContent("Estudio Acústico");
    expect(player).toHaveTextContent("1 / 2");

    const seekSlider = screen.getByLabelText("Posición de reproducción");
    fireEvent.change(seekSlider, { target: { value: "500" } });
    fireEvent.mouseUp(seekSlider);
    const audioEl = document.querySelector("audio") as HTMLAudioElement;
    expect(audioEl.currentTime).toBeCloseTo(110.5, 1);

    const volSlider = screen.getByLabelText("Volumen");
    fireEvent.change(volSlider, { target: { value: "0.4" } });
    expect(audioEl.volume).toBeCloseTo(0.4, 2);

    await user.click(screen.getByRole("button", { name: "Silenciar" }));
    expect(audioEl.muted).toBe(true);
    expect(screen.getByRole("button", { name: "Activar sonido" })).toBeInTheDocument();

    await user.click(screen.getByTitle("Ver pistas en Descargas"));
    expect(await screen.findByRole("region", { name: "Descargas de la carpeta" })).toBeInTheDocument();
  });
});
