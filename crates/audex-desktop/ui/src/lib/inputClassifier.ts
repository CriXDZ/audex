import type { SourceKind, UserFacingError } from "../services/contracts";

type ClassifiedInput = "empty" | "url" | "localPath" | "plainText";

export function stripOuterQuotes(raw: string): string {
  const trimmed = raw.trim();
  if (
    trimmed.length >= 2 &&
    ((trimmed.startsWith('"') && trimmed.endsWith('"')) ||
      (trimmed.startsWith("'") && trimmed.endsWith("'")))
  ) {
    return trimmed.slice(1, -1).trim();
  }
  return trimmed;
}

export function classifyInput(raw: string): ClassifiedInput {
  const value = stripOuterQuotes(raw);
  if (!value) return "empty";
  if (/^https?:\/\/\S+/i.test(value)) return "url";
  if (
    /^[A-Za-z]:[\\/]/.test(value) ||
    /^\\\\[^\\]+\\/.test(value) ||
    /^\/[^\s]/.test(value)
  ) {
    return "localPath";
  }
  return "plainText";
}

export function validateSourceInput(
  kind: SourceKind,
  raw: string
): UserFacingError | null {
  const classified = classifyInput(raw);

  if (classified === "empty") {
    return {
      headline: "No se pudo completar",
      summary: "Pega un enlace o selecciona un archivo primero.",
      remediation: null,
      retryable: false
    };
  }

  if (kind === "url" && classified === "localPath") {
    return {
      headline: "Ruta de archivo detectada",
      summary: "Pegaste la ruta de un archivo local estando en Enlace web.",
      remediation: "Cambia a la pestaña Archivo local para procesarlo.",
      retryable: false
    };
  }

  if (kind === "url" && classified === "plainText") {
    return {
      headline: "Enlace no reconocido",
      summary: "Por ahora necesitas pegar un enlace web completo.",
      remediation: "Asegúrate de que empiece por http:// o https://.",
      retryable: false
    };
  }

  if (kind === "localFile" && classified === "url") {
    return {
      headline: "Enlace web detectado",
      summary: "Pegaste un enlace web estando en Archivo local.",
      remediation: "Cambia a la pestaña Enlace web para procesarlo.",
      retryable: false
    };
  }

  return null;
}
