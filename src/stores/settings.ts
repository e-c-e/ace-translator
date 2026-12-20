// src/stores/settings.ts
import { defineStore } from 'pinia';
import { DEFAULT_WINDOW_OPACITY } from '@/utils/theme';

export const useSettingsStore = defineStore('settings', {
  state: () => ({
    theme: 'dark',
    /** 窗口背景不透明度（0.3–1.0） */
    windowOpacity: DEFAULT_WINDOW_OPACITY,
    /** 第一语言（默认翻译目标，如：中文） */
    primaryTarget: 'zh-CN',
    /** 第二语言（当源语言是第一语言时使用，如：英文） */
    secondaryTarget: 'en',
    /** 界面语言 */
    locale: 'zh-CN',
  }),
  actions: {
    setTheme(theme: string) {
      this.theme = theme;
    },
    setWindowOpacity(opacity: number) {
      this.windowOpacity = opacity;
    },
    setPrimaryTarget(lang: string) {
      this.primaryTarget = lang;
    },
    setSecondaryTarget(lang: string) {
      this.secondaryTarget = lang;
    },
    setLocale(locale: string) {
      this.locale = locale;
    },
  },
});
