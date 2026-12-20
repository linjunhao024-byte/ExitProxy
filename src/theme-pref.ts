export type ThemePref = "dark" | "light" | "system";
export type ResolvedTheme = "dark" | "light";

export const THEME_PREF_STORAGE_KEY = "v2rayn-theme-pref";
export const LEGACY_THEME_STORAGE_KEY = "v2rayn-theme";

export const THEME_PREF_OPTIONS: readonly ThemePref[] = ["dark", "light", "system"];

export function isThemePref(value: unknown): value is ThemePref {
  return value === "dark" || value === "light" || value === "system";
}

export function isResolvedTheme(value: unknown): value is ResolvedTheme {
  return value === "dark" || value === "light";
}

/** Parses the saved preference, migrating the legacy light/dark key when needed. */
export function parseThemePref(rawPref: string | null | undefined, rawLegacy?: string | null): ThemePref {
  if (isThemePref(rawPref)) return rawPref;
  if (rawLegacy === "dark" || rawLegacy === "light") return rawLegacy;
  return "system";
}

export function loadThemePref(): ThemePref {
  try {
    return parseThemePref(
      localStorage.getItem(THEME_PREF_STORAGE_KEY),
      localStorage.getItem(LEGACY_THEME_STORAGE_KEY),
    );
  } catch {
    return "system";
  }
}

export function resolveTheme(pref: ThemePref, systemDark: boolean): ResolvedTheme {
  if (pref === "dark" || pref === "light") return pref;
  return systemDark ? "dark" : "light";
}

export function nextThemePref(pref: ThemePref): ThemePref {
  if (pref === "dark") return "light";
  if (pref === "light") return "system";
  return "dark";
}

export function themePrefLabel(pref: ThemePref): string {
  if (pref === "dark") return "深色";
  if (pref === "light") return "浅色";
  return "跟随系统";
}