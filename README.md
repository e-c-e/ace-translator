# Ace Translator

Ace Translator 是一个基于 **Tauri 2 + Vue 3 + Rust** 的桌面 AI 翻译工具，面向高频阅读、写作与跨语言沟通场景。  
项目支持 OpenAI 兼容协议接入、多服务商切换、流式翻译与语音播放。

- GitHub: https://github.com/ace0109/ace-translator
- Changelog: [CHANGELOG.md](./CHANGELOG.md)

## 当前版本

当前版本：`v0.2.4`  
主要升级：所有窗口支持透明效果，可在设置中调节窗口背景不透明度。

## 核心特性

- OpenAI 协议统一接入：预置服务商 + 自定义服务商。
- 单服务商启用策略：同一时刻仅一个翻译服务商生效，避免冲突。
- 模型自由输入：`model / base_url` 不限制预设选项。
- 模型测速：支持多模型对比，列表可缓存并复用。
- 独立 TTS 模块：语音服务与翻译服务解耦，预置小米 MiMo TTS、智谱 GLM-TTS、Google Gemini TTS，以及免费的微软 Edge 朗读 / 本地 OpenAI 兼容 TTS。
- 原文/译文播放：支持一键语音合成播放与停止。
- 音标与知识解读：在译文下按需查看英语音标、翻译用法及相关领域概念说明；内容由当前 AI 服务商生成，不代表实时联网检索结果。
- 本地语言检测：优先使用 `whatlang`，减少额外网络请求。
- 本地安全：API Key 本地加密保存，历史记录落地 SQLite。
- 开机自启动：可在设置中开关，登录后后台驻留，用全局快捷键唤起。
- 窗口透明效果：所有窗口背景支持半透明，可在「设置 → 基础设置」中调节窗口不透明度（30%–100%，默认 85%），文字与控件保持不透明清晰。

## 预置服务商

翻译服务商预置：

- Zhipu
- OpenAI
- DeepSeek
- Xiaomi MiMo
- MiniMax
- Moonshot
- Ollama

语音服务商预置：

- Xiaomi MiMo TTS（`mimo-v2-tts`，chat/completions + audio）
- Zhipu GLM-TTS（`glm-tts`，audio/speech）
- Google Gemini TTS（`gemini-3.8-flash-tts`，interactions）
- 微软 Edge 朗读（免费、无需 API Key，WebSocket，非官方接口）
- 本地 TTS（OpenAI 兼容 `audio/speech`，如 Kokoro-FastAPI / GPT-SoVITS / IndexTTS，无需 API Key）

> 说明：预置仅包含服务商名称、默认模型和默认地址。  
> API Key、模型、地址等最终以用户配置为准。

## 技术栈

前端：

- Vue 3
- TypeScript
- Vite
- Pinia
- Vue Router
- Tailwind CSS

后端：

- Tauri 2
- Rust + Tokio
- SQLx (SQLite)
- Reqwest

## 快速开始

### 环境要求

- Node.js 18+
- pnpm 8+
- Rust stable toolchain
- Tauri 构建依赖（按操作系统安装，参考 Tauri 官方文档）

### 本地开发

```bash
pnpm install
pnpm tauri dev
```

### 前端独立调试

```bash
pnpm dev
```

### 类型检查

```bash
pnpm exec vue-tsc --noEmit
```

### Rust 检查与测试

```bash
cd src-tauri
cargo check
cargo test
```

## 打包构建

```bash
pnpm tauri build
```

常用脚本：

- `pnpm tauri:build:mac`
- `pnpm tauri:build:win`

> 签名与发布请按你的 CI/CD 或本地证书配置处理，不建议在仓库中提交任何私钥。

## 发布与自动更新（fork 版本）

本仓库通过 GitHub Actions 在云端构建安装包，本机无需安装 Rust/MSVC：

1. 修改 `src-tauri/tauri.conf.json` 中的 `version`；
2. 提交并推送代码；
3. 打与版本一致的标签并推送（例如 `v0.0.3`）；
4. `Release` 工作流会构建 macOS / Windows / Linux 产物并创建 GitHub Release。

需要在仓库 Secrets 中配置更新签名：

- `TAURI_SIGNING_PRIVATE_KEY`：私钥内容（可用 `pnpm tauri signer generate -w <path>` 生成）
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`：私钥密码

`tauri.conf.json` 中的更新地址与公钥需与自己的仓库和私钥匹配，私钥丢失后无法再签发可用更新。

## 配置说明

### 翻译服务商

在设置页启用一个翻译服务商并填写：

- `api_key`
- `model`
- `base_url`

### 语音服务商（TTS）

在设置页启用一个语音服务商并填写：

- `api_key`（Edge 朗读、本地 TTS 可留空）
- `model`（Edge 朗读不使用该字段，保留默认值即可）
- `base_url`
- `voice`（Edge 朗读填神经音色名，如 `zh-CN-XiaoxiaoNeural`）
- `audio_format`

本地 TTS 需先在本地启动 OpenAI 兼容服务，默认地址为 `http://localhost:8880/v1/audio/speech`（Kokoro-FastAPI 默认端口），也可改成其他自建服务地址。

> 说明：微软 Edge 朗读属于非官方免费接口，微软侧存在风控，部分网络会在握手阶段直接返回 403（当前开发环境实测如此）。遇到失败请切换到其他语音服务商。

### 自定义服务商

只要支持 OpenAI 兼容协议，即可新增自定义服务商并参与翻译。

## 项目结构

```text
.
├── src/                     # Vue 前端
├── src-tauri/               # Rust + Tauri 后端
├── docs/                    # VitePress 文档
├── CHANGELOG.md             # 发布日志
└── README.md
```

## 隐私与安全

- API Key 仅保存在本地数据库，且做本地加密处理。
- 翻译历史默认保存在本地 SQLite，可在应用内清理。
- 开源分支不包含任何私钥或内网接口依赖。

## 贡献指南

欢迎通过 Issue / PR 参与贡献：

1. Fork 仓库并创建功能分支。
2. 提交前执行类型检查和测试。
3. 提交清晰的变更说明与复现步骤。

## License

本项目采用 [MIT License](./LICENSE)。
