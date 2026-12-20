# Changelog

All notable changes to this project are documented in this file.

## [0.2.4] - 2026-12-20

### Added

- Adjustable window transparency: all windows (main, settings, history, logs, about, permissions) now render a semi-transparent background, so the desktop shows through while text and controls stay opaque. A "Window opacity" slider in Settings → Basic adjusts it live (30%–100%, default 85%) and persists the value in the database. Dropdowns, dialogs and switch thumbs stay opaque enough to remain legible at low opacity.

## [0.2.3] - 2026-12-06

### Added

- Launch-at-startup toggle in settings (uses the Tauri autostart plugin, no extra permissions needed).

### Fixed

- Theme now re-syncs from the backend whenever a window regains focus or visibility, so the popup translator no longer stays dark after switching to light mode (hidden windows could miss the `settings-changed` event).
- Theme application is centralized in `src/utils/theme.ts` and also sets `color-scheme` so native controls follow the theme.

## [0.2.2] - 2026-12-01

### Changed

- "Test connection" for local speech endpoints now appends an actionable hint (service not started or wrong port) instead of only the raw socket error.

## [0.2.1] - 2026-12-01

### Fixed

- Speech synthesis no longer rejects providers whose API key is optional (Edge read-aloud, local TTS) with "missing API Key".
- Local and LAN endpoints bypass the system proxy, so `localhost` TTS/Ollama requests are no longer forwarded to a proxy (which returned HTTP 502 on Windows with Clash and similar tools).
- Failed local-endpoint synthesis now reports a clear "cannot connect to local service" hint instead of a raw proxy error.

## [0.2.0] - 2026-11-30

### Added

- Google Gemini TTS speech provider preset (`gemini-3.8-flash-tts`), calling the Gemini `interactions` API with `x-goog-api-key` auth and returning WAV audio.
- Microsoft Edge read-aloud speech provider (`edge`): free, keyless WebSocket synthesis with `zh-CN-XiaoxiaoNeural` as the default voice. Unofficial endpoint; some networks get HTTP 403 during the handshake (observed in the current dev environment), so it may need a different network to work.
- Local OpenAI-compatible TTS preset (`local`), defaulting to `http://localhost:8880/v1/audio/speech` (Kokoro-FastAPI) with API key optional.

### Changed

- Gemini TTS requests use a 120s timeout to accommodate slower long-text synthesis.
- Speech base URLs now accept `ws://` / `wss://` in addition to `http(s)://`.

## [0.1.0] - 2026-11-30

### Added

- Zhipu GLM-TTS speech provider preset (`glm-tts`): calls the OpenAI-compatible `audio/speech` endpoint and plays the returned binary audio.

### Changed

- Speech requests are dispatched per provider protocol: `chat/completions` with an `audio` field (Xiaomi MiMo) or `audio/speech` with binary responses (Zhipu GLM-TTS).

> Versions 0.0.3–0.0.9 shipped before this file was kept up to date; see GitHub Releases for their notes.

## [0.0.2] - 2026-03-23

### Added

- Unified provider architecture based on OpenAI-compatible protocol.
- New preset providers: Xiaomi MiMo, MiniMax, Moonshot.
- Custom provider create/delete support in settings.
- Standalone TTS module (decoupled from translation provider).
- Xiaomi TTS support for speech synthesis.
- Audio playback buttons for both source text and translated text.
- Unified backend error-code envelope and frontend parsing helpers.

### Changed

- Translation provider enable strategy is now single-select (only one active at a time).
- Model configuration switched to free-text input.
- Model benchmark upgraded to multi-model dialog with cache/restore.
- Local language detection now uses `whatlang` (no extra model request for detection).
- VitePress homepage content refreshed to match current product capabilities.

### Fixed

- Provider enable toggle state mismatch issue.
- Main translation page provider display/update inconsistencies.
- Multiple settings-page interaction bugs around provider switching and validation.

### Open-source compliance updates

- Removed private keys and internal-only helper files from open-source branch.
- Removed hardcoded built-in secret key fallback.
- Switched default release/download references to GitHub public endpoints.
- Rewrote README as open-source friendly documentation.

### Verification

- `cargo check` passed.
- `cargo test` passed.
- `pnpm exec vue-tsc --noEmit` passed.
