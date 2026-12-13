# Formatos, calidad de audio y perfiles de volumen

[← Volver al README](../README.md) · [Guía de uso](guide.md) · [Doctor y problemas](doctor.md) · [Aviso legal](compliance.md)

Elige el formato según el dispositivo donde escucharás el resultado, conserva la señal cuando sea posible y usa el volumen que mejor se adapte a tu forma de escuchar.

## Elige el formato

| Formato | Tamaño aprox. | Compatibilidad | Cuándo elegirlo |
| :--- | :--- | :--- | :--- |
| **Opus** (`.opus`) | Muy ligero | Celulares modernos, VLC, navegadores, foobar2000 | **Mejor opción general** cuando busques calidad alta con poco espacio. |
| **MP3** (`.mp3`) | Ligero / medio | Universal: cualquier auto, TV, reproductor o teléfono | Cuando el archivo deba funcionar en cualquier dispositivo. |
| **M4A** (`.m4a`) | Ligero | Sistemas macOS, iOS, reproductores portátiles y dispositivos móviles modernos | Ideal para dispositivos móviles y reproductores compatibles con **AAC**. |
| **FLAC** (`.flac`) | Grande | Reproductores Hi-Fi, PC, Android y apps modernas | Para conservar el audio sin pérdida mediante compresión FLAC, por ejemplo desde un maestro WAV/FLAC. |
| **WAV** (`.wav`) | Muy grande | Editores de audio, Audacity, DAWs y cualquier sistema | Para edición profesional. El contenedor WAV no admite carátula incrustada como MP3, M4A, FLAC u Opus. |

## Copia directa sin pérdida

Piensa en una fotografía nítida:

- **Recomprimir** es fotografiar esa foto con otra cámara: el resultado puede parecerse, pero pierde algo de detalle y tarda más.
- **Copia directa** es conservar el stream de audio bit a bit. Audex puede actualizar el contenedor y añadir portada y metadatos.

Audex llama internamente a este mecanismo **Smart Remux**. En **Audex Studio** lo reconoces por el chip discreto **Directo**, visible junto a los datos de la pista cuando el formato y la calidad actuales permiten la copia.

Audex puede copiar directamente cuando:

1. El origen ya está en **Opus** y solicitas **Opus** con calidad **Óptima**, o está en **AAC** y solicitas **M4A** con calidad **Óptima**.
2. El perfil de volumen es **Original** o **Sin recomprimir**, de modo que la señal de audio no se modifica.

El stream de audio se copia bit a bit, sin pérdida de calidad y con una conversión casi inmediata. Audex puede ajustar el contenedor y escribir portada y metadatos durante el proceso.

## Pasar un audio comprimido a FLAC no mejora el sonido

Si una grabación o fuente multimedia ya está comprimida, por ejemplo en Opus o AAC a 128 kbps, las frecuencias descartadas durante esa compresión ya no existen en el archivo. Convertirlo después a **FLAC** o **WAV** aumenta el tamaño, pero no recupera ese detalle: sonará igual que el original.

Por eso, cuando eliges **FLAC** o **WAV** desde una fuente comprimida con pérdida, Audex Studio muestra un aviso. La ficha de la pista permite ver el códec y el bitrate reales del origen.

**FLAC o WAV sí aportan valor** al convertir un archivo local de alta resolución que ya es sin pérdida, o cuando necesitas una copia sin compresión para editarla en otro programa.

## Perfiles de volumen

Cada pista llega con un volumen distinto. Audex Studio ofrece nombres amigables; la CLI usa los valores técnicos:

| Audex Studio | Valor en la CLI | Qué hace | Recomendado para... |
| :--- | :--- | :--- | :--- |
| **Original** | `off` | Mantiene el volumen y la dinámica exactamente como vienen. | Conservar el audio intacto. |
| **Sin recomprimir** | `replay-gain` | Mide el volumen y guarda una etiqueta de ajuste sin recomprimir el audio. | Reproductores compatibles como foobar2000, Poweramp, VLC o MusicBee. |
| **Equilibrado** | `streaming` | Normaliza al nivel estándar de distribución digital (−14 LUFS). | **Uso diario**, listas de reproducción y celular. |
| **Portátil** | `portable` | Usa un volumen equilibrado y conservador (−16 LUFS). | Viajes, auriculares y escucha prolongada. |
| **Radio / Podcast** | `broadcast` | Trabaja con un margen dinámico amplio (−23 LUFS). | Podcasts, entrevistas y material de emisión. |
| **Potente** | `club` | Refuerza la presencia con techo seguro contra saturación (−10.5 LUFS). | Sesiones de DJ, fiestas y parlantes potentes. |
| **Personalizado** | `--target-lufs` | Permite fijar un nivel exacto; Studio también permite ajustar el techo en dBTP. | Usuarios avanzados con una medida objetivo propia. |

## Calidad y revisión acústica

### Calidad de salida

| En Audex Studio | En la CLI | Comportamiento |
| :--- | :--- | :--- |
| **Óptima** | `best` | Usa copia directa cuando es posible o una calidad alta eficiente en formatos comprimidos: 160 kbps en Opus, 256 kbps en AAC/M4A y VBR 0 en MP3. |
| **Sin pérdida** | `lossless` | Usa FLAC sin pérdida o WAV PCM de 24 bits para no recortar calidad. |
| **Alta** | — | Usa VBR 0 en MP3 o 320 kbps en Opus/M4A; en FLAC y WAV no se aplica un bitrate. |
| **Manual** | `bitrate` | Fija un bitrate entre 32 y 1411 kbps en los formatos comprimidos compatibles. |

La CLI también admite `vbr0` y `vbr2` de forma explícita para MP3: alrededor de 245 kbps y 190 kbps respectivamente.

### Revisión acústica

La CLI con `--analyze` revisa el archivo resultante y muestra:

- **Pico máximo** y **nivel RMS** (volumen promedio real).
- **Factor de cresta:** indica si conserva la dinámica o quedó demasiado comprimido.
- **Muestras en clipping:** avisan si alguna parte llegó a saturar o recortarse.

En Studio, **Revisar calidad al terminar** ejecuta el mismo análisis, pero la versión actual no muestra el informe final de estas métricas.

<details>
<summary><strong>Referencia técnica del motor DSP (v0.4.1)</strong></summary>

| Perfil | Objetivo | Límite o parámetro True Peak | Rango (`LRA`) | Procesamiento |
| :--- | :--- | :--- | :--- | :--- |
| `off` | Original | — | — | Copia directa o codificación sin filtro de sonoridad. |
| `replay-gain` | −18.0 LUFS (referencia) | −1.0 dBTP (parámetro de medición) | 11 LU (parámetro) | Medición en una pasada y escritura de `REPLAYGAIN_TRACK_GAIN` y `REPLAYGAIN_TRACK_PEAK` sin recodificar ni aplicar un limitador; el pico guardado refleja el true peak medido. |
| `streaming` | −14.0 LUFS | −1.5 dBTP | 11 LU | Normalización EBU R128 en dos pasadas (`linear=true`) mediante un intermedio sin pérdida. |
| `portable` | −16.0 LUFS | −1.5 dBTP | 11 LU | Normalización EBU R128 en dos pasadas (`linear=true`). |
| `broadcast` | −23.0 LUFS | −1.0 dBTP | 7 LU | Normalización EBU R128 en dos pasadas (`linear=true`). |
| `club` | −10.5 LUFS | −1.0 dBTP | 9 LU | Normalización en dos pasadas y limitador look-ahead: `alimiter=limit=-1.0dB:attack=5:release=50`. |

- **Remuestreo SoXR:** si cambia la frecuencia de muestreo o se reduce a 16 bits en WAV/FLAC, Audex usa `aresample=resampler=soxr:precision=28:dither_method=shibata` cuando `FFmpeg` incluye SoXR y `swr` como alternativa. Si no cambia la frecuencia ni la profundidad, omite el filtro para conservar la señal bit-exact.
- **Preservación de 24 bits:** WAV en modo sin pérdida utiliza `pcm_s24le`.

</details>
