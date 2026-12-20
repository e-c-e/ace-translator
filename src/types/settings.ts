// src/types/settings.ts
export interface AppSettings {
  apiKey: string;
  theme: 'light' | 'dark';
  globalShortcut: string;
  targetLanguage: string;
  /** 窗口背景不透明度（0.3–1.0） */
  windowOpacity: number;
}