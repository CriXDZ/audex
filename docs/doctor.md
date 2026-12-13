# Doctor: instalación y solución de problemas

[← Volver al README](../README.md) · [Guía de uso](guide.md) · [Formatos y volumen](profiles.md) · [Aviso legal](compliance.md)

Audex es ligero y no instala servicios en segundo plano ni empaqueta binarios pesados sin permiso. El Doctor comprueba lo necesario para que la conversión funcione y te ayuda a repararlo.

## Qué necesita Audex

Audex se apoya en dos herramientas gratuitas y extendidas del ecosistema multimedia:

1. **`yt-dlp`:** lee la información y el flujo de audio de los enlaces web.
2. **`FFmpeg`:** convierte, empaqueta, ajusta el volumen y corta capítulos.

`audex doctor` revisa esas dos herramientas y los permisos de escritura del directorio actual y de la carpeta local de Audex.

## Repara el entorno con un comando o un clic

### En Audex CLI

Comprueba el equipo con:

```bash
audex doctor
```

Para iniciar la reparación automática —actualizar `yt-dlp` en la carpeta local e instalar `FFmpeg` en Windows—:

```bash
audex doctor --fix
```

### En Audex Studio

1. Pulsa el botón de engranaje (**Estado del motor**) en la esquina superior derecha. Su punto superpuesto indica si el motor está listo, tiene avisos o requiere reparación.
2. Abre el panel **Estado del motor**.
3. Pulsa **Reparar automáticamente** cuando la acción esté disponible y espera a que termine la barra de progreso.

> [!NOTE]
> En **Windows**, la reparación automática descarga `yt-dlp` y `FFmpeg` sin intervención manual. En **macOS** y **Linux**, puede actualizar `yt-dlp` automáticamente y, si falta `FFmpeg`, muestra el comando exacto para instalarlo con tu gestor de paquetes (`brew`, `apt`, `pacman` o `dnf`).

## Errores comunes

| Qué ves en pantalla | Por qué ocurre | Solución rápida |
| :--- | :--- | :--- |
| **Error `403 Forbidden`** | El servidor rechazó la solicitud o actualizó su protocolo público y tu versión local de `yt-dlp` requiere actualización. | Ejecuta **`audex doctor --fix`** o usa **Reparar automáticamente** en Studio, y verifica que la fuente sea pública y accesible legítimamente. |
| **Error `429 Too Many Requests`** | El servidor aplicó un límite temporal de solicitudes desde tu conexión. | Respeta el límite de tasa esperando unos minutos antes de reintentar. |
| **Recurso privado con sesión propia** | El servidor requiere autenticación del titular del recurso. | Solo para recursos propios o con autorización legítima conforme a los términos del servicio, indica tu archivo de sesión en CLI con `--cookies "./cookies.txt"`. |
| **Falta `FFmpeg` o `yt-dlp`** | Es la primera ejecución en el equipo o las herramientas fueron movidas de lugar. | Ejecuta **`audex doctor --fix`**. En macOS o Linux, instala `FFmpeg` con `brew` o `apt` si el Doctor lo indica. |
| **Aviso `swr (sin libsoxr)`** | `FFmpeg` funciona, pero no incluye el motor de remuestreo `libsoxr`. | No bloquea las descargas. Si quieres máxima precisión al cambiar frecuencias, instala una compilación de `FFmpeg` que incluya SoXR. |
| **Fallo de conexión o DNS** | No hay acceso a Internet, la VPN bloquea la salida o el firewall restringe `yt-dlp`. | Comprueba la conexión, el proxy y las reglas del firewall antes de reintentar. |

<details>
<summary><strong>Caso técnico: runtime JavaScript externo (<code>deno</code>)</strong></summary>

Algunas fuentes multimedia web requieren que `yt-dlp` disponga de un intérprete JavaScript externo para leer metadatos públicos. Audex no necesita Deno por defecto.

Si aparece este error, instala [Deno](https://deno.com) y actualiza `yt-dlp`:

```bash
audex doctor --fix
```

</details>

## Dónde busca Audex las herramientas

1. Primero busca en el **`PATH`** general del sistema operativo.
2. Si no están ahí, revisa la carpeta local privada:
   - **Windows:** `%APPDATA%\audex\bin\`
   - **macOS:** `~/Library/Application Support/audex/bin/`
   - **Linux:** `~/.local/share/audex/bin/`

<details>
<summary><strong>Instalación manual global (opcional)</strong></summary>

Si prefieres instalar las herramientas de forma global en tu sistema:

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

</details>

<details>
<summary><strong>Salida JSON para automatización</strong></summary>

Comprueba el entorno desde otro script con:

```bash
audex doctor --json
```

El resultado incluye `ready` (`true`/`false`), `warnings`, `failures`, `summary` y el arreglo `tools` con el estado, la ruta, la versión, las comprobaciones y las sugerencias de `ffmpeg`, `yt-dlp` y `environment`.

</details>
