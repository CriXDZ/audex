#!/usr/bin/env bash
set -euo pipefail

TARGET="all"
MODE="release"
BUNDLE="false"
SKIP_CHECKS="false"
CLEAN="false"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --target)
      TARGET="${2:-}"
      shift 2
      ;;
    --mode)
      MODE="${2:-}"
      shift 2
      ;;
    --bundle)
      BUNDLE="true"
      shift
      ;;
    --skip-checks)
      SKIP_CHECKS="true"
      shift
      ;;
    --clean)
      CLEAN="true"
      shift
      ;;
    -h|--help)
      echo "Uso: ./scripts/build.sh [--target all|cli|desktop] [--mode release|debug] [--bundle] [--skip-checks] [--clean]"
      exit 0
      ;;
    *)
      echo "Argumento no reconocido: $1" >&2
      exit 1
      ;;
  esac
done

case "$TARGET" in
  all|cli|desktop) ;;
  *) echo "Target invalido: $TARGET (usa all, cli o desktop)" >&2; exit 1 ;;
esac

case "$MODE" in
  release|debug) ;;
  *) echo "Mode invalido: $MODE (usa release o debug)" >&2; exit 1 ;;
esac

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
DIST_ROOT="$REPO_ROOT/dist"
UI_DIR="$REPO_ROOT/crates/audex-desktop/ui"
DESKTOP_DIR="$REPO_ROOT/crates/audex-desktop"

VERSION="$(grep -E '^[[:space:]]*version[[:space:]]*=' "$REPO_ROOT/Cargo.toml" | head -n 1 | sed -E 's/.*"([^"]+)".*/\1/')"
START_TS="$(date +%s)"

write_sha256() {
  local file_path="$1"
  local file_dir
  local file_name
  file_dir="$(dirname "$file_path")"
  file_name="$(basename "$file_path")"
  if command -v sha256sum >/dev/null 2>&1; then
    (cd "$file_dir" && sha256sum "$file_name") > "${file_path}.sha256"
  elif command -v shasum >/dev/null 2>&1; then
    (cd "$file_dir" && shasum -a 256 "$file_name") > "${file_path}.sha256"
  else
    echo "No se encontro sha256sum ni shasum en el PATH" >&2
    exit 1
  fi
}

build_frontend() {
  (
    cd "$UI_DIR"
    if [[ ! -d node_modules ]]; then
      echo "[BUILD] Instalando dependencias frontend (npm ci)"
      npm ci
    fi
    echo "[BUILD] Validando TypeScript (npx tsc --noEmit)"
    npx tsc --noEmit
    echo "[BUILD] Compilando bundle frontend (npm run build)"
    npm run build
  )
}

echo "============================================================"
echo " AUDEX BUILD PIPELINE | v${VERSION} | Target=${TARGET} | Mode=${MODE} | Bundle=${BUNDLE}"
echo " Raiz: ${REPO_ROOT}"
echo "============================================================"

cd "$REPO_ROOT"

if [[ "$CLEAN" == "true" && -d "$DIST_ROOT" ]]; then
  echo "[BUILD] Limpiando dist/..."
  rm -rf "$DIST_ROOT"
fi

FRONTEND_BUILT="false"

if [[ "$SKIP_CHECKS" == "false" ]]; then
  if [[ ! -d "$UI_DIR/dist" ]]; then
    build_frontend
    FRONTEND_BUILT="true"
  fi
  echo "[BUILD] Verificando formato Rust (cargo fmt --all -- --check)"
  cargo fmt --all -- --check
  echo "[BUILD] Ejecutando Clippy (cargo clippy --workspace --all-targets -- -D warnings)"
  cargo clippy --workspace --all-targets -- -D warnings
  echo "[BUILD] Ejecutando tests del workspace (cargo test --workspace)"
  cargo test --workspace
fi

ARTIFACTS=()

if [[ "$TARGET" == "all" || "$TARGET" == "cli" ]]; then
  CARGO_ARGS=(build -p audex)
  if [[ "$MODE" == "release" ]]; then
    CARGO_ARGS+=(--release)
  fi
  echo "[BUILD] Compilando binario CLI (cargo ${CARGO_ARGS[*]})"
  cargo "${CARGO_ARGS[@]}"

  CLI_SRC="$REPO_ROOT/target/$MODE/audex"
  if [[ ! -f "$CLI_SRC" ]]; then
    echo "No se encontro el binario CLI en: $CLI_SRC" >&2
    exit 1
  fi

  mkdir -p "$DIST_ROOT/cli"
  CLI_DEST="$DIST_ROOT/cli/audex"
  cp "$CLI_SRC" "$CLI_DEST"
  chmod +x "$CLI_DEST"
  write_sha256 "$CLI_DEST"
  ARTIFACTS+=("$CLI_DEST")
fi

if [[ "$TARGET" == "all" || "$TARGET" == "desktop" ]]; then
  if [[ "$FRONTEND_BUILT" == "false" ]]; then
    build_frontend
    FRONTEND_BUILT="true"
  fi

  TAURI_ARGS=(--yes @tauri-apps/cli@2 build)
  if [[ "$MODE" == "debug" ]]; then
    TAURI_ARGS+=(--debug)
  fi
  if [[ "$BUNDLE" == "false" ]]; then
    TAURI_ARGS+=(--no-bundle)
  fi

  echo "[BUILD] Compilando Desktop Tauri v2 (npx ${TAURI_ARGS[*]})"
  (
    cd "$DESKTOP_DIR"
    npx "${TAURI_ARGS[@]}"
  )

  DESK_SRC="$REPO_ROOT/target/$MODE/audex-desktop"
  if [[ ! -f "$DESK_SRC" ]]; then
    echo "No se encontro el binario Desktop en: $DESK_SRC" >&2
    exit 1
  fi

  mkdir -p "$DIST_ROOT/desktop"
  DESK_DEST="$DIST_ROOT/desktop/Audex-Studio"
  cp "$DESK_SRC" "$DESK_DEST"
  chmod +x "$DESK_DEST"
  write_sha256 "$DESK_DEST"
  ARTIFACTS+=("$DESK_DEST")

  if [[ "$BUNDLE" == "true" ]]; then
    BUNDLE_DIR="$REPO_ROOT/target/$MODE/bundle"
    INST_DIR="$DIST_ROOT/desktop/installers"
    mkdir -p "$INST_DIR"
    while IFS= read -r -d '' file; do
      dest="$INST_DIR/$(basename "$file")"
      cp "$file" "$dest"
      write_sha256 "$dest"
      ARTIFACTS+=("$dest")
    done < <(find "$BUNDLE_DIR" -maxdepth 2 -type f \( -name "*.deb" -o -name "*.rpm" -o -name "*.AppImage" -o -name "*.dmg" \) -print0 2>/dev/null || true)
  fi
fi

END_TS="$(date +%s)"
ELAPSED="$((END_TS - START_TS))"

echo ""
echo "============================================================"
echo " COMPILACION COMPLETADA | Audex v${VERSION} | Tiempo total: ${ELAPSED} s"
echo "============================================================"
for item in "${ARTIFACTS[@]}"; do
  size_bytes="$(wc -c < "$item" | tr -d ' ')"
  size_mib="$(awk -v b="$size_bytes" 'BEGIN { printf "%.2f", b / 1048576 }')"
  echo " - ${item#"$REPO_ROOT/"} (${size_mib} MiB)"
  echo "   SHA256: ${item#"$REPO_ROOT/"}.sha256"
done
echo "============================================================"
