export type AppTheme = 'light' | 'dark';

export const MIN_WINDOW_OPACITY = 0.3;
export const MAX_WINDOW_OPACITY = 1;
export const DEFAULT_WINDOW_OPACITY = 0.85;

export function normalizeTheme(theme?: string | null): AppTheme {
  return theme === 'light' ? 'light' : 'dark';
}

export function applyThemeClass(theme?: string | null): void {
  const root = document.documentElement;
  const next = normalizeTheme(theme);
  root.classList.toggle('dark', next === 'dark');
  // 让原生控件（滚动条、输入框）跟随主题
  root.style.colorScheme = next;
}

export function normalizeWindowOpacity(value?: number | string | null): number {
  const parsed = typeof value === 'string' ? Number.parseFloat(value) : value;
  if (typeof parsed !== 'number' || !Number.isFinite(parsed)) {
    return DEFAULT_WINDOW_OPACITY;
  }
  return Math.min(MAX_WINDOW_OPACITY, Math.max(MIN_WINDOW_OPACITY, parsed));
}

// 将窗口背景不透明度写入 CSS 变量，所有窗口的底色都会实时跟随
export function applyWindowOpacity(opacity?: number | string | null): void {
  document.documentElement.style.setProperty(
    '--window-opacity',
    String(normalizeWindowOpacity(opacity)),
  );
}
