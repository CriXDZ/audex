import { useCallback, useEffect, useLayoutEffect, useState } from "react";

export type ThemeMode = "dark" | "light";

const THEME_STORAGE_KEY = "audex.theme";
const LIGHT_MEDIA_QUERY = "(prefers-color-scheme: light)";

interface ThemeState {
  mode: ThemeMode;
  explicit: boolean;
}

function resolveInitialTheme(): ThemeState {
  try {
    const saved = window.localStorage.getItem(THEME_STORAGE_KEY);
    if (saved === "light" || saved === "dark") {
      return { mode: saved, explicit: true };
    }
  } catch {
    // fallback a preferencia del sistema
  }

  const prefersLight =
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia(LIGHT_MEDIA_QUERY).matches;

  return { mode: prefersLight ? "light" : "dark", explicit: false };
}

export function useTheme() {
  const [state, setState] = useState<ThemeState>(resolveInitialTheme);

  useLayoutEffect(() => {
    document.documentElement.dataset.theme = state.mode;
    document.documentElement.style.colorScheme = state.mode;
  }, [state.mode]);

  useEffect(() => {
    if (state.explicit || typeof window.matchMedia !== "function") return;
    const media = window.matchMedia(LIGHT_MEDIA_QUERY);
    const onChange = (event: MediaQueryListEvent) => {
      setState({ mode: event.matches ? "light" : "dark", explicit: false });
    };
    media.addEventListener("change", onChange);
    return () => media.removeEventListener("change", onChange);
  }, [state.explicit]);

  const toggleTheme = useCallback(() => {
    setState((prev) => {
      const next: ThemeMode = prev.mode === "dark" ? "light" : "dark";
      try {
        window.localStorage.setItem(THEME_STORAGE_KEY, next);
      } catch {
        // entorno sin storage persistente
      }
      return { mode: next, explicit: true };
    });
  }, []);

  return {
    theme: state.mode,
    toggleTheme
  };
}
