<script setup lang="ts">
import { onMounted, onUnmounted, watch } from 'vue';
import { useSettingsStore } from './stores/settings';
import { isTauriEnv } from './utils/env';
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import i18n from './locales';
import type { Ref } from 'vue';
import { applyThemeClass, applyWindowOpacity, normalizeTheme, normalizeWindowOpacity } from './utils/theme';
import Toaster from './components/common/Toaster.vue';

// Cast locale to Ref for type safety in non-legacy mode
const locale = i18n.global.locale as unknown as Ref<string>;

const settingsStore = useSettingsStore();
const store = useSettingsStore();

// Apply the stored theme before mount to avoid a flash; falls back to dark.
applyThemeClass(store.theme);
applyWindowOpacity(store.windowOpacity);

// Keep the class in sync with the store, whichever window triggered the change.
watch(
  () => settingsStore.theme,
  (theme) => applyThemeClass(theme),
);
watch(
  () => settingsStore.windowOpacity,
  (opacity) => applyWindowOpacity(opacity),
);

let unlistenSettings: UnlistenFn | null = null;

const syncFromBackend = async () => {
  if (!isTauriEnv()) return;
  try {
    const settings: any = await invoke('get_settings');
    if (!settings) return;
    settingsStore.setTheme(normalizeTheme(settings.theme));
    settingsStore.setWindowOpacity(normalizeWindowOpacity(settings.window_opacity));
    settingsStore.setPrimaryTarget(settings.primary_target || 'zh-CN');
    settingsStore.setSecondaryTarget(settings.secondary_target || 'en');
    settingsStore.setLocale(settings.locale || 'zh-CN');
    locale.value = settings.locale || 'zh-CN';
    applyThemeClass(settings.theme);
    applyWindowOpacity(settings.window_opacity);
  } catch (error) {
    console.error('Failed to load settings:', error);
  }
};

// Windows that were hidden while the theme changed can miss the event,
// so re-read settings whenever this window regains focus.
const handleWindowActive = () => {
  void syncFromBackend();
};

onMounted(async () => {
  if (!isTauriEnv()) return;

  unlistenSettings = await listen<any>('settings-changed', (event) => {
    const s = event.payload;
    if (!s) return;
    settingsStore.setTheme(normalizeTheme(s.theme));
    settingsStore.setWindowOpacity(normalizeWindowOpacity(s.window_opacity));
    settingsStore.setPrimaryTarget(s.primary_target || 'zh-CN');
    settingsStore.setSecondaryTarget(s.secondary_target || 'en');
    settingsStore.setLocale(s.locale || 'zh-CN');
    locale.value = s.locale || 'zh-CN';
    applyThemeClass(s.theme);
    applyWindowOpacity(s.window_opacity);
  });

  await syncFromBackend();

  window.addEventListener('focus', handleWindowActive);
  document.addEventListener('visibilitychange', handleWindowActive);
});

onUnmounted(() => {
  unlistenSettings?.();
  window.removeEventListener('focus', handleWindowActive);
  document.removeEventListener('visibilitychange', handleWindowActive);
});
</script>

<template>
  <div class="h-screen w-screen text-foreground antialiased overflow-y-auto">
    <router-view></router-view>
    <Toaster />
  </div>
</template>
