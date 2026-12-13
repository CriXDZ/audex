<div align="center">

<img src="crates/audex-desktop/icons/icon_1024.png" alt="Logotipo de Audex" width="84" />

# Audex

**Convierte archivos de audio locales o enlaces públicos compatibles a MP3, Opus, M4A, FLAC o WAV, con volumen parejo y carátulas listas directamente en tu PC.**

<p align="center">
  <a href="https://github.com/CriXDZ/audex/releases/latest"><img src="https://img.shields.io/github/v/release/CriXDZ/audex?style=flat-square&amp;label=Version&amp;color=0ea5e9" alt="Última versión" /></a>
  <a href="https://github.com/CriXDZ/audex/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/CriXDZ/audex/ci.yml?branch=main&amp;label=CI&amp;style=flat-square" alt="Estado de integración continua" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-Apache_2.0-blue?style=flat-square" alt="Licencia Apache 2.0" /></a>
  <a href="https://github.com/CriXDZ/audex/releases"><img src="https://img.shields.io/badge/Platform-Windows_%7C_macOS_%7C_Linux-lightgrey?style=flat-square" alt="Windows, macOS y Linux" /></a>
</p>

<p align="center">
  <a href="https://github.com/CriXDZ/audex/releases/latest"><strong>Descargar última versión (.msi / CLI)</strong></a> ·
  <a href="docs/guide.md">Guía de uso</a> ·
  <a href="docs/profiles.md">Formatos y volumen</a> ·
  <a href="docs/doctor.md">Doctor y problemas</a> ·
  <a href="docs/compliance.md">Marco legal y Anti-DRM</a>
</p>

</div>

---

**Audex** te ayuda a organizar y preparar tu música o grabaciones personales en el formato que necesites, sin complicaciones ni programas pesados. Funciona completamente en tu computadora: no envía tus archivos a servidores externos, no guarda historial y no recopila datos de uso.

Está pensado para trabajar con tus propios archivos (`.mp3`, `.wav`, `.flac`, `.m4a`, `.opus`, `.mp4`, `.mkv`), obras con licencias abiertas o dominio público y enlaces multimedia públicos compatibles a los que tengas acceso legítimo.

## Audex Studio vs. Audex CLI

|                   | **Audex Studio** (App visual)                                                             | **Audex CLI** (Terminal)                                                   |
| :---------------- | :---------------------------------------------------------------------------------------- | :------------------------------------------------------------------------- |
| **Ideal para**    | Uso diario con clics, vista previa y reproductor integrado                                | Scripts, automatización y trabajo rápido desde consola                     |
| **Qué acepta**    | Archivos de tu computadora (selector o arrastrar y soltar) y enlaces públicos compatibles | Enlaces multimedia públicos compatibles (`http://` o `https://`)           |
| **Opciones**      | Formato, calidad, volumen, capítulos y modo claro u oscuro                                | Asistente paso a paso o comandos directos                                  |
| **Extras**        | Pestaña **Descargas** con carátulas, reproducción inmediata y papelera segura             | Revisión automática de calidad, manejo de duplicados y salida para scripts |
| **Mantenimiento** | Botón **Estado del motor** y actualizaciones automáticas en Windows (`.msi`)              | Comando `audex doctor --fix` para revisar y reparar el entorno             |

## Empieza en 3 pasos

### 1. Descarga Audex

Ve a [**Descargar última versión (.msi / CLI)**](https://github.com/CriXDZ/audex/releases/latest) y elige el instalador **`.msi`** de **Audex Studio** o el ejecutable de **Audex CLI** para Windows (en macOS y Linux puedes compilarlo desde el código fuente). Si usas Windows, no necesitas instalar compiladores ni herramientas de programación.

### 2. Prepara el motor

Audex utiliza dos herramientas gratuitas muy conocidas (`FFmpeg` y `yt-dlp`) y puede dejarlas listas por ti:

- **En Audex Studio:** abre **Estado del motor** (icono de engranaje arriba a la derecha) y pulsa **Reparar automáticamente** si falta algún componente.
- **En Audex CLI:** ejecuta en tu terminal:

  ```bash
  audex doctor --fix
  ```

> [!TIP]
> En **Windows**, la reparación automática instala ambas herramientas en una carpeta privada de tu usuario sin tocar configuraciones globales del sistema. En **macOS** y **Linux**, actualiza `yt-dlp` y te muestra el comando exacto para instalar `FFmpeg`.

### 3. Convierte tu primer archivo o enlace

- **En Audex Studio:** arrastra un archivo de audio o video sobre la ventana (o pega un enlace público compatible), pulsa **Inspeccionar**, elige el formato y el volumen que prefieras, y haz clic en **Convertir** o **Descargar**.
- **En Audex CLI:**

  ```bash
  audex --url "https://example.com/media/audio-sample" --format mp3 --quality vbr0
  ```

## Qué hace por ti

- **Conserva la calidad original cuando es posible:** si el archivo ya está en el formato correcto y no necesita cambios de volumen, Audex lo copia directamente sin volver a comprimirlo (en Studio aparece el aviso discreto **Directo**).
- **Empareja el volumen entre canciones:** evita que una pista suene muy baja y la siguiente demasiado fuerte, protegiendo el sonido contra distorsión.
- **Carátulas y datos ordenados:** guarda el título, el artista, el álbum y la portada dentro del archivo final cuando el formato lo admite.
- **Divide pistas largas por capítulos:** si un archivo o grabación incluye capítulos, puedes separarlos automáticamente en pistas numeradas.
- **Biblioteca lista para escuchar:** desde la pestaña **Descargas** de Studio ves tus pistas con su portada, puedes reproducirlas al instante, abrir la carpeta o enviarlas a la papelera con confirmación.
- **Fácil de diagnosticar:** si algo falta en tu equipo, el Doctor te dice qué ocurre y te ayuda a solucionarlo.

## Resumen rápido de formatos

| Formato  | Cuándo elegirlo                                                                              |
| :------- | :------------------------------------------------------------------------------------------- |
| **Opus** | Cuando buscas muy buena calidad ocupando muy poco espacio en celulares o PC modernos.        |
| **MP3**  | Cuando quieres compatibilidad total en cualquier auto, televisor, USB o reproductor clásico. |
| **M4A**  | Ideal para móviles, tabletas y reproductores modernos compatibles con AAC.                   |
| **FLAC** | Para archivar música o grabaciones sin pérdida de calidad, conservando carátula y metadatos. |
| **WAV**  | Audio sin comprimir pensado para edición; ocupa más espacio y no guarda carátula incrustada. |

---

<details>
<summary><strong>Detalles de ingeniería de audio</strong></summary>

- **Copia directa (_Smart Remux_):** cuando el códec de origen coincide con el destino (`Opus` o `AAC/M4A`), la calidad es **Óptima** y el perfil de volumen no modifica la señal, Audex remultiplexa el flujo bit a bit sin recodificar.
- **Normalización EBU R128 en dos pasadas:** analiza primero la sonoridad integrada y el rango dinámico sobre un intermedio sin pérdida para aplicar ganancia lineal en la segunda pasada, evitando bombeos artificiales.
- **Remuestreo SoXR:** cuando se cambia la frecuencia de muestreo o la profundidad de bits, utiliza `aresample=resampler=soxr:precision=28:dither_method=shibata` si está disponible en `FFmpeg`.
- **ReplayGain 2.0 no destructivo:** mide el volumen y escribe etiquetas `REPLAYGAIN_TRACK_GAIN` y `REPLAYGAIN_TRACK_PEAK` sin recomprimir el audio.
- **Escritura segura:** trabaja en memoria y sobre archivos parciales protegidos bajo guardia RAII, validando el contenedor antes de renombrar el archivo final y limpiando temporales si cancelas con `Ctrl+C` o **Cancelar**.

</details>

<details>
<summary><strong>Perfiles de volumen</strong></summary>

| En Audex Studio     | En la CLI       | Qué hace                                                              | Recomendado para...                            |
| :------------------ | :-------------- | :-------------------------------------------------------------------- | :--------------------------------------------- |
| **Original**        | `off`           | Mantiene el volumen y la dinámica exactamente como vienen.            | Conservar el archivo intacto.                  |
| **Sin recomprimir** | `replay-gain`   | Guarda una etiqueta de volumen (−18.0 LUFS) sin recomprimir el audio. | Reproductores compatibles con ReplayGain 2.0.  |
| **Equilibrado**     | `streaming`     | Ajusta a un nivel uniforme (−14.0 LUFS) para uso diario.              | Listas de reproducción y escucha diaria.       |
| **Portátil**        | `portable`      | Volumen moderado (−16.0 LUFS) con buen margen dinámico.               | Auriculares, viajes y escucha prolongada.      |
| **Radio / Podcast** | `broadcast`     | Nivel estándar de radiodifusión (−23.0 LUFS).                         | Voz, entrevistas y podcasts.                   |
| **Potente**         | `club`          | Refuerza la presencia (−10.5 LUFS) con limitador a −1.0 dBTP.         | Parlantes potentes y sesiones de alta energía. |
| **Personalizado**   | `--target-lufs` | Permite elegir el objetivo LUFS exacto (y techo dBTP en Studio).      | Ajustes propios avanzados.                     |

Más detalles técnicos en [Formatos, calidad y volumen](docs/profiles.md).

</details>

<details>
<summary><strong>Comandos frecuentes de Audex CLI</strong></summary>

```bash
# Abrir el asistente guiado paso a paso
audex

# Convertir a MP3 compatible con cualquier dispositivo
audex --url "https://example.com/media/audio-sample" --format mp3 --quality vbr0

# Dividir una grabación larga en archivos por cada capítulo
audex --url "https://example.com/media/session-chapters" --chapters

# Emparejar el volumen en dos pasadas (-14 LUFS) y analizar el resultado
audex --url "https://example.com/media/audio-sample" --loudness-profile streaming --analyze

# Guardar etiqueta de volumen ReplayGain 2.0 sin recomprimir
audex --url "https://example.com/media/audio-sample" --replay-gain
```

Consulta todas las banderas disponibles en [la guía de uso](docs/guide.md).

</details>

<details>
<summary><strong>Instalación manual de <code>FFmpeg</code> y <code>yt-dlp</code></strong></summary>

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
# Instala o actualiza yt-dlp localmente con: audex doctor --fix

# Arch / Manjaro
sudo pacman -S ffmpeg yt-dlp
```

Audex busca primero estas herramientas en el `PATH` del sistema y, si no están, en su carpeta local privada (`%APPDATA%\audex\bin\` en Windows, `~/Library/Application Support/audex/bin/` en macOS y `~/.local/share/audex/bin/` en Linux). Revisa más opciones en [Doctor y problemas](docs/doctor.md).

</details>

<details>
<summary><strong>Compilación desde el código fuente</strong></summary>

Con **Rust (stable)** y **Node.js** instalados, los scripts del proyecto verifican formato, Clippy (`-D warnings`), tests de Rust y Vitest, compilación de la interfaz y generan los binarios con su archivo `.sha256` en `dist/`:

```powershell
# Windows (PowerShell)
.\scripts\build.ps1                             # Todo, con verificaciones
.\scripts\build.ps1 -Target cli -SkipChecks     # Solo CLI
.\scripts\build.ps1 -Target desktop -Bundle     # Desktop + instaladores (.msi / NSIS)
```

```bash
# Linux / macOS
./scripts/build.sh                              # Todo, con verificaciones
./scripts/build.sh --target cli --skip-checks   # Solo CLI
./scripts/build.sh --target desktop --bundle    # Desktop + instaladores
```

</details>

## Documentación

- **[Guía de uso paso a paso](docs/guide.md)** — Cómo usar Audex Studio y la CLI desde cero.
- **[Formatos, calidad y volumen](docs/profiles.md)** — Qué formato elegir, copia directa y perfiles de volumen.
- **[Doctor y problemas](docs/doctor.md)** — Solución de errores frecuentes y reparación del entorno.
- **[Marco legal y Anti-DRM](docs/compliance.md)** — Alcance legal, privacidad sin telemetría y canales de contacto.

## Marco Legal, Anti-DRM y Licencia

Audex es software libre de propósito técnico general que se ejecuta al 100% en el dispositivo del usuario, sin telemetría ni servidores de alojamiento. **No incluye, facilita ni promueve la elusión de medidas tecnológicas de protección (DRM)** como Widevine, FairPlay o PlayReady, ni está afiliado a ninguna plataforma comercial de terceros. Su uso debe limitarse exclusivamente a archivos propios, obras de dominio público o con licencias abiertas, investigación y copias personales legítimamente autorizadas.

Distribuido bajo la **[Apache License, Version 2.0](LICENSE)** (con exención de garantías en Sección 7 y limitación de responsabilidad en Sección 8). Revisa el marco completo en **[docs/compliance.md](docs/compliance.md)**.
