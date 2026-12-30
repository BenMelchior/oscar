import { createContext, useCallback, useContext, useEffect, useState } from 'react';

type Theme = 'light' | 'dark' | 'system';

const THEME_KEY = 'oscar_theme';

/** When set, kiosk display settings control `<html>` instead of the user preference. */
let kioskThemeOverride: 'light' | 'dark' | null = null;

function getSystemTheme(): 'light' | 'dark' {
  return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
}

function getStoredTheme(): Theme {
  return (localStorage.getItem(THEME_KEY) as Theme) ?? 'system';
}

function applyTheme(theme: Theme): void {
  if (kioskThemeOverride !== null) return;
  const resolved = theme === 'system' ? getSystemTheme() : theme;
  applyResolvedDocumentTheme(resolved);
}

/** Apply light/dark to `<html>` (Tailwind CSS variables live on the document root). */
export function applyResolvedDocumentTheme(resolved: 'light' | 'dark'): void {
  document.documentElement.classList.toggle('dark', resolved === 'dark');
}

/** Restore the signed-in user's theme preference after leaving a scoped view (e.g. kiosk). */
export function restoreStoredDocumentTheme(): void {
  kioskThemeOverride = null;
  applyTheme(getStoredTheme());
}

/** Pin document theme to kiosk display settings (overrides user preference until cleared). */
export function setKioskDocumentTheme(resolved: 'light' | 'dark'): void {
  kioskThemeOverride = resolved;
  applyResolvedDocumentTheme(resolved);
}

interface ThemeContextValue {
  theme: Theme;
  setTheme: (theme: Theme) => void;
  resolvedTheme: 'light' | 'dark';
}

const ThemeContext = createContext<ThemeContextValue | null>(null);

export function ThemeProvider({ children }: { children: React.ReactNode }) {
  const [theme, setThemeState] = useState<Theme>(getStoredTheme);
  const [resolvedTheme, setResolvedTheme] = useState<'light' | 'dark'>(() =>
    theme === 'system' ? getSystemTheme() : theme
  );

  const setTheme = useCallback((t: Theme) => {
    setThemeState(t);
    localStorage.setItem(THEME_KEY, t);
    const resolved = t === 'system' ? getSystemTheme() : t;
    setResolvedTheme(resolved);
    applyTheme(t);
  }, []);

  useEffect(() => {
    applyTheme(theme);
    setResolvedTheme(theme === 'system' ? getSystemTheme() : theme);

    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    const handleChange = () => {
      if (theme === 'system') {
        const resolved = mq.matches ? 'dark' : 'light';
        setResolvedTheme(resolved);
        applyTheme('system');
      }
    };
    mq.addEventListener('change', handleChange);
    return () => mq.removeEventListener('change', handleChange);
  }, [theme]);

  return (
    <ThemeContext.Provider value={{ theme, setTheme, resolvedTheme }}>
      {children}
    </ThemeContext.Provider>
  );
}

export function useTheme() {
  const ctx = useContext(ThemeContext);
  if (!ctx) throw new Error('useTheme must be used within ThemeProvider');
  return ctx;
}
