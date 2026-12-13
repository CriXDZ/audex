# Guía de uso paso a paso

[← Volver al README](../README.md) · [Formatos y volumen](profiles.md) · [Doctor y problemas](doctor.md) · [Aviso legal](compliance.md)

Esta guía explica cómo usar **Audex Studio** (la aplicación visual) y **Audex CLI** (la herramienta de terminal) para procesar archivos locales y fuentes multimedia públicas compatibles.

## Audex Studio

Audex Studio es la forma más cómoda de trabajar: ves la portada, eliges las opciones con clics y escuchas el resultado sin salir de la app.

### Elige el origen

En la barra superior tienes tres pestañas: **Enlace web**, **Archivo local** y **Descargas**.

- **Enlace web:** pega el enlace de una fuente multimedia pública compatible para procesar su pista de audio.
- **Archivo local:** pulsa **Elegir archivo** para seleccionar un audio o video que ya tengas en tu computadora (`.mp3`, `.m4a`, `.opus`, `.ogg`, `.flac`, `.wav`, `.webm`, `.mp4`, `.mkv`).
- **Arrastrar y soltar:** arrastra un archivo desde el Explorador y suéltalo sobre la ventana; Audex lo selecciona e inspecciona automáticamente.

### Inspecciona antes de descargar

Pulsa **Inspeccionar** para ver el título, artista, duración, códec original, carátula y número de capítulos.

Si la fuente y las opciones actuales permiten una copia directa, aparecerá el chip discreto **Directo**. Indica que el audio puede guardarse bit a bit, sin recomprimir y sin pérdida.

### Ajusta la salida

En el panel derecho puedes definir:

- **Formato:** `OPUS`, `MP3`, `M4A`, `FLAC` o `WAV`.
- **Calidad:** `Óptima`, `Sin pérdida`, `Alta` o `Manual` con bitrate en kbps.
- **Volumen:** los perfiles rápidos **Original**, **Sin recomprimir**, **Equilibrado** y **Potente**. El botón **Más perfiles** añade **Portátil**, **Radio / Podcast** y **Personalizado**.
- **Guardar en:** por defecto apunta a la carpeta **Descargas** del sistema. Pulsa **Cambiar** para elegir otra ubicación.
- **Opciones:** activa **Revisar calidad al terminar** para ejecutar el análisis acústico del archivo; en la versión actual, Studio no presenta el informe final de métricas. También puedes activar **Separar por capítulos** para convertir los capítulos en pistas independientes.

### Descarga y sigue el progreso

Pulsa **Descargar [formato]** para una fuente web o **Convertir a [formato]** para un archivo local. El progreso aparece en tiempo real y puedes detener la tarea con **Cancelar**.

Al terminar, la notificación de la esquina superior derecha incluye **Abrir** para ir al archivo guardado.

### Explora tu biblioteca

La pestaña **Descargas** reúne lo que guardas en la carpeta de destino:

- **Carátulas automáticas**: las primeras 12 se cargan de inmediato y el resto se carga de forma diferida al entrar en pantalla.
- **Reproducción desde la fila** o desde el **Mini Reproductor**: play/pausa, pista anterior y siguiente, progreso, volumen y silencio.
- **Abrir carpeta** para mostrar los archivos en tu explorador.
- **Mover a la papelera** con confirmación; el archivo va a la papelera de reciclaje del sistema en lugar de eliminarse de forma permanente.

### Comprueba y repara el motor

Pulsa el botón de engranaje (**Estado del motor**) en la esquina superior derecha. El punto superpuesto indica si todo está listo, hay avisos o falta alguna herramienta.

El panel **Estado del motor** muestra el estado de `yt-dlp`, `FFmpeg` y el entorno. Si Audex puede resolverlo automáticamente, pulsa **Reparar automáticamente** y espera a que termine la actualización.

El tema Claro/Oscuro se alterna con el botón contiguo de la esquina superior derecha. Audex recuerda tu elección y, si nunca la cambias, sigue la preferencia del sistema.

## Audex CLI

Ejecuta `audex` sin argumentos para abrir el asistente interactivo:

```bash
audex
```

El asistente solo pregunta lo que todavía no indicaste en la línea de comandos:

1. Enlace web (`http://` o `https://`).
2. Formato final (`Opus`, `M4A`, `MP3`, `FLAC` o `WAV`).
3. Perfil de calidad (`Best / Smart Remux`, `Lossless`, `VBR0` o bitrate personalizado).
4. Perfil de volumen (`Desactivada`, `ReplayGain 2.0 (Bit-Exact)`, `Streaming (-14 LUFS)`, `Portátil (-16 LUFS)`, `Broadcast (-23 LUFS)` o `Club / DJ (-10.5 LUFS)`).

## Recetas rápidas

### MP3 universal para celular, USB o auto

```bash
audex --url "https://example.com/media/audio-sample" --format mp3 --quality vbr0
```

### Opus con copia directa cuando sea posible

```bash
audex --url "https://example.com/media/audio-sample"
```

### Sesión o grabación dividida por capítulos

```bash
audex --url "https://example.com/media/session-chapters" --chapters
```

Cada capítulo se guarda numerado (`01 - Intro`, `02 - Tema…`) con el nombre del álbum y el número de pista listos para tu reproductor.

### Volumen uniforme entre pistas

```bash
# Ajuste real para escucha diaria (-14 LUFS)
audex --url "https://example.com/media/audio-sample" --loudness-profile streaming

# Etiqueta de volumen sin tocar el audio
audex --url "https://example.com/media/audio-sample" --replay-gain
```

### Convertir un archivo que ya está en tu PC

La CLI procesa enlaces web. Para archivos locales, usa **Audex Studio**: abre **Archivo local**, elige formato y volumen y pulsa **Convertir a [formato]**.

## Archivos repetidos y cancelación segura

- **Si el archivo ya existe**, Audex no lo sobrescribe de forma automática: crea `nombre (1).ext`, `nombre (2).ext`, etc. Usa `--conflict overwrite` (o `--overwrite`) para reemplazarlo y `--conflict skip` para omitirlo.
- **Si cancelas el proceso** con `Ctrl+C` en la terminal o **Cancelar** en Studio, Audex detiene la tarea y elimina los archivos temporales incompletos.

## Referencia de la CLI

### Subcomandos disponibles

- `audex convert [URL]`: equivalente explícito al modo directo; acepta el enlace sin escribir `--url`.
- `audex doctor [--fix]`: revisa `FFmpeg`, `yt-dlp` y los permisos de escritura del directorio actual y de la carpeta local de Audex. Con `--fix` inicia la reparación automática; con `--json` emite el reporte estructurado.

<details>
<summary><strong>Tabla completa de banderas (<code>v0.4.1</code>)</strong></summary>

| Flag | Argumento | Por defecto | Descripción |
| :--- | :--- | :--- | :--- |
| `-u`, `--url` | `<URL>` | _Ninguno_ | Enlace `http://` o `https://` a procesar (obligatorio en modo no interactivo). |
| `-o`, `--output-dir` | `<OUTPUT_DIR>` | `.` | Carpeta donde se guardarán los archivos resultantes. |
| `-f`, `--format` | `<FORMAT>` | `opus` (no TTY) | Formato de salida: `opus`, `m4a`, `mp3`, `flac`, `wav`. |
| `-q`, `--quality` | `<QUALITY>` | `best` (no TTY) | Calidad: `best`, `lossless`, `bitrate`, `vbr0`, `vbr2`. |
| `--bitrate` | `<BITRATE>` | _Ninguno_ | Tasa fija en kbps (entre `32` y `1411`). Obligatoria cuando `--quality bitrate`. |
| `-n`, `--normalize` | _Booleano_ | `false` | Activa normalización equilibrada (`portable`, −16 LUFS). |
| `--loudness-profile` | `<LOUDNESS_PROFILE>` | `off` | Perfil de sonoridad: `off`, `streaming`, `portable`, `broadcast`, `club`, `replay-gain`. |
| `--target-lufs` | `<TARGET_LUFS>` | _Ninguno_ | Objetivo LUFS personalizado (ej. `--target-lufs -15.5`). |
| `--replay-gain` | _Booleano_ | `false` | Activa etiquetas ReplayGain 2.0 sin recomprimir. Incompatible con `--loudness-profile` y `--target-lufs`. |
| `--analyze` | _Booleano_ | `false` | Analiza el archivo final y muestra pico máximo, RMS, factor de cresta y clipping. |
| `--cookies` | `<PATH>` | _Ninguno_ | Ruta a un archivo de cookies Netscape solo para recursos propios o con acceso legítimo autorizado. |
| `--conflict` | `<CONFLICT>` | `rename` | Qué hacer si el archivo existe: `rename`, `overwrite`, `skip`. Incompatible con `--overwrite`. |
| `--overwrite` | _Booleano_ | `false` | Sobrescribe el archivo existente. Incompatible con `--conflict`. |
| `--chapters` | _Booleano_ | `false` | Divide la pista en archivos individuales usando los capítulos detectados. |
| `--name` | `<NAME>` | _Según pista_ | Nombre personalizado para el archivo final. |
| `-v`, `--verbose` | _Contador_ | `0` | Muestra más detalle técnico (`-v`, `-vv`, `-vvv`). Incompatible con `--quiet`. |
| `--quiet` | _Booleano_ | `false` | Silencia la barra de progreso y los mensajes informativos. Incompatible con `-v` y `--json`. |
| `--json` | _Booleano_ | `false` | Emite eventos NDJSON por línea en `stdout` para scripts. Incompatible con `--quiet`. |
| `-h`, `--help` | _Ninguno_ | — | Muestra la ayuda de la CLI. |
| `-V`, `--version` | _Ninguno_ | — | Muestra la versión instalada. |

</details>

<details>
<summary><strong>Precedencia e incompatibilidades de volumen</strong></summary>

Entre las opciones compatibles, la precedencia es:

1. `--target-lufs <valor>`
2. `--loudness-profile <perfil>`
3. `-n` / `--normalize` (equivale a `portable`)
4. La pregunta del asistente interactivo, o `off` en modo no interactivo

`--replay-gain` es una alternativa incompatible con `--loudness-profile` y `--target-lufs`; no se resuelve por precedencia. Si se combina con `--normalize`, tiene prioridad.

</details>
