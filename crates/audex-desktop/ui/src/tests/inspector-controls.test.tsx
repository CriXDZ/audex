import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createMockAudexClient } from "./mocks/audexClientMock";

const mockClient = createMockAudexClient();
vi.mock("../services/audexClient", () => ({
  audexClient: mockClient
}));

const { App } = await import("../App");

describe("Controles del Inspector y contrato de exportacion", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockClient.getDefaultDestination.mockResolvedValue("C:\\Users\\Test\\Downloads");
    mockClient.listFolderTracks.mockResolvedValue([]);
    mockClient.pickDestinationFolder.mockResolvedValue("D:\\MusicaStudio");
  });

  it("envia formato, calidad manual, volumen personalizado, switches y carpeta elegida", async () => {
    const user = userEvent.setup();
    render(<App />);

    await waitFor(() => expect(mockClient.getDefaultDestination).toHaveBeenCalled());

    await user.click(screen.getByRole("radio", { name: "MP3" }));
    expect(screen.getByRole("button", { name: /Descargar MP3/i })).toBeInTheDocument();

    await user.click(screen.getByRole("radio", { name: "Manual" }));
    const kbpsInput = screen.getByLabelText("Bitrate en kbps");
    await user.clear(kbpsInput);
    await user.type(kbpsInput, "320");

    await user.click(screen.getByRole("button", { name: /Más perfiles/i }));
    await user.click(screen.getByRole("button", { name: /Personalizado/i }));

    const lufsInput = screen.getByLabelText(/Objetivo \(LUFS\)/i);
    await user.clear(lufsInput);
    await user.type(lufsInput, "-13.5");
    await user.click(screen.getByRole("button", { name: "Aplicar" }));

    await user.click(screen.getByRole("switch", { name: "Revisar calidad al terminar" }));
    await user.click(screen.getByRole("switch", { name: "Separar por capítulos" }));

    await user.click(screen.getByRole("button", { name: /Cambiar/i }));
    await waitFor(() => {
      expect(window.localStorage.getItem("audex.custom_output_dir")).toBe("D:\\MusicaStudio");
    });

    const urlInput = screen.getByPlaceholderText(/Pega un enlace/i);
    await user.type(urlInput, "https://example.com/media/audio-sample");
    await user.click(screen.getByRole("button", { name: /Descargar MP3/i }));

    expect(mockClient.startExport).toHaveBeenCalledTimes(1);
    const [, kind, rawUrl, sentSettings] = mockClient.startExport.mock.calls[0];
    expect(kind).toBe("url");
    expect(rawUrl).toBe("https://example.com/media/audio-sample");
    expect(sentSettings).toEqual({
      format: "Mp3",
      quality: "manual",
      manualBitrateKbps: 320,
      volume: "custom",
      customLufs: -13.5,
      customTruePeak: -1.5,
      checkQualityAfter: true,
      splitChapters: true,
      destinationDir: "D:\\MusicaStudio"
    });
  });

  it("cierra el popover de perfiles al pulsar Escape", async () => {
    const user = userEvent.setup();
    render(<App />);

    await user.click(screen.getByRole("button", { name: /Más perfiles/i }));
    expect(screen.getByRole("dialog", { name: "Perfiles adicionales de volumen" })).toBeInTheDocument();

    await user.keyboard("{Escape}");
    await waitFor(() => {
      expect(
        screen.queryByRole("dialog", { name: "Perfiles adicionales de volumen" })
      ).not.toBeInTheDocument();
    });
  });
});
