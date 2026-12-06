export type AppTheme = 'light' | 'dark';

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
