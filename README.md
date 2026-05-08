# Littlebird Clone

A desktop AI assistant clone of [Littlebird](https://littlebird.ai). It captures screen text and meeting audio, stores it as searchable memory, and lets the user chat with an AI that knows their work context.

## Status

**Phase 1 of 8 — Foundation only.** The app shell, navigation, IPC bridge, system tray, and stub modules are in place. Capture, storage, AI, and auth are wired up in later phases.

## Tech stack

- **Desktop shell:** Tauri 2.x
- **Frontend:** React 18, TypeScript, Vite, Tailwind CSS v4, react-router-dom v6
- **Backend:** Rust (inside Tauri)
- **Targets:** macOS (Apple Silicon + Intel), Windows 10/11

## Prerequisites

- [Node.js](https://nodejs.org/) 20 or later
- npm (ships with Node)
- [Rust](https://rustup.rs/) (stable toolchain)
- macOS: Xcode Command Line Tools (`xcode-select --install`)
- Windows: Microsoft C++ Build Tools and WebView2 (WebView2 ships with Windows 11 and most updated Windows 10 installs)

See the [Tauri 2 prerequisites](https://tauri.app/start/prerequisites/) for the full list.

## Run

```bash
npm install
npm run tauri dev
```

The first `cargo` build of `src-tauri` is slow (5–10 minutes). Subsequent runs are fast.

## What works in Phase 1

- A native window opens with a left sidebar and three navigable pages: **Chat**, **Meeting Notes**, **Settings**.
- The Chat page has a **Test IPC** button that calls a Rust command and renders `pong`.
- A system tray icon (macOS menu bar / Windows system tray) shows a menu: **Open Window**, **Pause Capture** (no-op for now), **Quit**.
- `dotenvy` loads `.env` at startup. Environment variable names for later phases are documented in `.env.example`.

## Roadmap

| Phase | Scope                                                                         |
| ----- | ----------------------------------------------------------------------------- |
| 1     | **Foundation (this phase)**                                                   |
| 2     | Supabase auth + Postgres + R2 storage                                         |
| 3     | LLM router: Gemini → Cerebras → Groq → OpenRouter → Claude → OpenAI fallback  |
| 4     | Screen text capture (macOS + Windows)                                         |
| 5     | Meeting audio capture                                                         |
| 6     | Embeddings + pgvector search                                                  |
| 7     | Meeting notes UI                                                              |
| 8     | Settings UI, code signing, packaging                                          |

## Project layout

```
src/                   React frontend
  components/          UI components (filled in later phases)
  hooks/               React hooks
  lib/api.ts           Wrapper over Tauri invoke()
  pages/               Top-level views
  types/               Shared TypeScript types
  App.tsx              Router + sidebar layout
  main.tsx             Entry
  index.css            Tailwind v4 entry
src-tauri/src/         Rust backend
  capture/             Phase 4 + 5 stubs (screen + audio)
  storage/             Phase 2 stubs (Supabase + R2)
  llm/                 Phase 3 stub (router)
  ipc/                 Tauri commands exposed to the frontend
  tray.rs              System tray
  lib.rs               Tauri Builder
  main.rs              Entry
.env.example           Env-var documentation (filled in later phases)
```

## Scripts

| Command               | What it does                                   |
| --------------------- | ---------------------------------------------- |
| `npm run tauri dev`   | Start the desktop app in dev mode              |
| `npm run tauri build` | Build native installers                        |
| `npm run dev`         | Start the Vite frontend only (browser, no IPC) |
| `npm run typecheck`   | Run `tsc --noEmit`                             |
