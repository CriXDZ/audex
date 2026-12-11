<div align="center">

<img src="crates/audex-desktop/icons/icon_1024.png" alt="Logotipo de Audex" width="88" />

# Audex

**Descarga y convierte audio con calidad de estudio, desde una app visual o tu terminal.**

<p align="center">
  <a href="https://github.com/CriXDZ/audex/releases"><img src="https://img.shields.io/badge/Version-0.4.0-0ea5e9?style=flat-square" alt="Versión 0.4.0" /></a>
  <a href="https://github.com/CriXDZ/audex/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/CriXDZ/audex/ci.yml?branch=main&amp;label=CI&amp;style=flat-square" alt="Estado de integración continua" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-Apache_2.0-blue?style=flat-square" alt="Licencia Apache 2.0" /></a>
  <a href="https://github.com/CriXDZ/audex/releases"><img src="https://img.shields.io/badge/Platform-Windows_%7C_macOS_%7C_Linux-lightgrey?style=flat-square" alt="Windows, macOS y Linux" /></a>
</p>

<p align="center">
  <a href="docs/guide.md">Guía de uso</a> ·
  <a href="docs/profiles.md">Formatos y volumen</a> ·
  <a href="docs/doctor.md">Doctor y problemas</a> ·
  <a href="docs/compliance.md">Aviso legal</a>
</p>

</div>

Audex convierte enlaces web en **MP3**, **Opus**, **M4A**, **FLAC** o **WAV**, con metadatos ordenados y volumen consistente. Audex Studio también admite archivos locales, mientras que la CLI mantiene el control directo para terminal y automatización.

## Elige tu experiencia

| | **Audex Studio** | **Audex CLI** |
| :--- | :--- | :--- |
| **Ideal para** | Uso diario: inspeccionar, ajustar y descargar con clics | Terminal, scripts y automatización |
| **Interacción** | Pestañas, vista previa, biblioteca y mini reproductor | Asistente guiado o comandos directos con salida JSON |
| **Extras** | Tema claro/oscuro, separación opcional por capítulos y reparación del entorno | Capítulos, cookies de sesión y políticas de conflicto |

## Empieza en 3 pasos

### 1. Descarga Audex

Ve a [**GitHub Releases**](https://github.com/CriXDZ/audex/releases) y elige **Audex Studio** o **Audex CLI** para tu sistema. No necesitas instalar Rust, C++ ni compilar nada.

### 2. Prepara el motor

Audex utiliza `yt-dlp` y `FFmpeg`:

- **En Studio:** pulsa el botón de engranaje (**Estado del motor**) arriba a la derecha y, si hace falta, **Reparar automáticamente**.
- **En la terminal:** comprueba o repara el entorno con:

  ```bash
  audex doctor --fix
  ```

> [!TIP]
> En Windows, Studio puede instalar automáticamente `yt-dlp` y `FFmpeg`. En macOS y Linux, puede actualizar `yt-dlp` y muestra el comando exacto para instalar `FFmpeg` cuando falta.

### 3. Convierte tu primera pista

- **En Studio:** pega un enlace o elige un archivo, pulsa **Inspeccionar**, revisa la portada y los datos, ajusta las opciones y pulsa **Descargar [formato]** o **Convertir a [formato]**.
- **En la terminal:**

  ```bash
  audex --url "https://example.com/media/video" --format mp3 --quality vbr0
  ```

## Qué hace por ti

- **Copia directa sin pérdida.** Cuando el formato, la calidad y el perfil de volumen lo permiten, Audex conserva el audio bit a bit; en Studio lo indicas con el chip discreto **Directo**.
- **Volumen equilibrado entre pistas.** Perfiles con objetivos reales para streaming, escucha portátil, radio, auriculares o sesiones DJ, con protección contra saturación.
- **Carátulas y metadatos listos.** Título, artista, álbum, año y portada quedan incrustados cuando el formato lo permite.
- **Capítulos bajo demanda.** Activa **Separar por capítulos** en Studio o `--chapters` en la CLI para guardar cada capítulo como una pista numerada.
- **Biblioteca dentro de la app.** La pestaña **Descargas** incluye carátulas, reproducción inmediata, acceso a la carpeta y borrado seguro con confirmación.
- **Entorno reparable.** El Doctor revisa el equipo desde la terminal o desde el botón **Estado del motor** de Studio.

## Formatos de audio

| Formato | Punto fuerte |
| :--- | :--- |
| **Opus** | Excelente calidad con poco espacio; excelente opción general. |
| **MP3** | Compatibilidad universal con celulares, TVs, USB y reproductores antiguos. |
| **M4A** | Integración natural con iPhone, iPad, Mac y el ecosistema Apple. |
| **FLAC** | Compresión sin pérdida para archivar y conservar los originales. |
| **WAV** | Audio sin comprimir para edición; ocupa más espacio y no admite carátula incrustada. |

<details>
<summary><strong>Perfiles de volumen y referencia rápida</strong></summary>

| En Audex Studio | En la CLI | Qué hace |
| :--- | :--- | :--- |
| **Original** | `off` | Mantiene el audio y la dinámica tal como vienen. |
| **Sin recomprimir** | `replay-gain` | Guarda una etiqueta de volumen recomendada sin tocar el audio. |
| **Equilibrado** | `streaming` | Normaliza a −14 LUFS para la escucha diaria. |
| **Portátil** | `portable` | Usa un nivel más conservador: −16 LUFS. |
| **Radio / Podcast** | `broadcast` | Trabaja con un margen amplio: −23 LUFS. |
| **Potente** | `club` | Refuerza la presencia con techo seguro: −10.5 LUFS. |
| **Personalizado** | `--target-lufs` | Permite fijar un objetivo exacto desde la terminal. |

La guía completa incluye los criterios técnicos de cada perfil: [Formatos, calidad y volumen](docs/profiles.md).

</details>

<details>
<summary><strong>Comandos avanzados de Audex CLI</strong></summary>

```bash
# Asistente guiado
audex

# MP3 compatible con cualquier dispositivo
audex --url "https://example.com/media/video" --format mp3 --quality vbr0

# Dividir un concierto o álbum con capítulos
audex --url "https://example.com/media/album" --chapters

# Igualar el volumen entre canciones
audex --url "https://example.com/media/video" --loudness-profile streaming

# Analizar el resultado
audex --url "https://example.com/media/video" --analyze
```

Consulta [la guía de uso](docs/guide.md) para la referencia completa de banderas.

</details>

<details>
<summary><strong>Instalar <code>yt-dlp</code> y <code>FFmpeg</code> manualmente</strong></summary>

```powershell
# Windows (winget)
winget install Gyan.FFmpeg
winget install yt-dlp.yt-dlp
```

```bash
# macOS (Homebrew)
brew install ffmpeg yt-dlp

# Debian / Ubuntu
sudo apt update && sudo apt install ffmpeg
# Actualiza yt-dlp con: audex doctor --fix

# Arch / Manjaro
sudo pacman -S ffmpeg yt-dlp
```

Audex busca primero en el `PATH` y después en su carpeta privada: `%APPDATA%\audex\bin\` en Windows, `~/Library/Application Support/audex/bin/` en macOS y `~/.local/share/audex/bin/` en Linux. Más opciones en [Doctor y solución de problemas](docs/doctor.md).

</details>

<details>
<summary><strong>Compilar desde el código fuente</strong></summary>

Con Rust, Node.js y las herramientas de compilación de tu sistema, un script genera la CLI y Desktop en `dist/`, con verificaciones de formato, clippy, tests y build del frontend:

```powershell
# Windows (PowerShell)
.\scripts\build.ps1                          # Todo, con checks
.\scripts\build.ps1 -Target cli -SkipChecks  # Solo CLI, rápido
.\scripts\build.ps1 -Target desktop -Bundle  # Desktop + instaladores
```

```bash
# Linux / macOS
./scripts/build.sh                              # Todo, con checks
./scripts/build.sh --target cli --skip-checks   # Solo CLI, rápido
./scripts/build.sh --target desktop --bundle    # Desktop + instaladores
```

Cada binario queda acompañado por su archivo `.sha256` para verificar su integridad.

</details>

## Documentación

- **[Guía de uso paso a paso](docs/guide.md)** — Audex Studio, asistente de terminal, recetas y referencia CLI.
- **[Formatos, calidad y volumen](docs/profiles.md)** — Qué formato elegir, copia directa, perfiles de sonoridad y análisis acústico.
- **[Doctor y solución de problemas](docs/doctor.md)** — Preparación del entorno y errores frecuentes.
- **[Marco legal y uso aceptable](docs/compliance.md)** — Alcance del proyecto, política anti-DRM, uso responsable y licencia.

## Roadmap

La integración con **Telegram** continúa en exploración; todavía no hay una fecha confirmada.

## Aviso legal

Audex es una herramienta de propósito general para archivo personal, investigación educativa y procesamiento de contenido público al que tengas acceso legítimo. No elude ni rompe protecciones DRM ni está asociada con plataformas de streaming de terceros. Consulta el [Marco Legal y Uso Aceptable](docs/compliance.md) y la licencia [Apache 2.0](LICENSE).
