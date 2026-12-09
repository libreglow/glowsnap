# Frontend ↔ Backend Communication Map

Audit of every Wails/Go boundary used by the React + TypeScript frontend.
Generated for the Tauri 2 + Rust migration. **Audit only — no code changes.**

## Scope and method

- Inspected `frontend/src/**` for imports from `wailsjs/go/` and `wailsjs/runtime/`.
- Treated `frontend/wailsjs/` as **generated bindings**, not application logic.
- Listed every App method the UI actually calls, plus bound-but-unused methods.
- Proposed Tauri replacements at the integration-layer level only.

## Target constraint

The React/TypeScript UI stays. Only the Wails integration layer is replaced:

```text
React frontend
  ↓
(new) Tauri invoke / listen + thin TS adapters
  ↓
Rust commands / events
  ↓
Rust services (ported from services/)
```

---

## Summary of frontend integration surface

| Category | Count | Notes |
| -------- | ----- | ----- |
| Files importing `wailsjs/go/main/App` | 6 | `App.tsx`, `Studio.tsx`, `Record.tsx`, `SettingsPanel.tsx`, `RecordingSettings.tsx`, `Editor.tsx` |
| Files importing `wailsjs/runtime` | 2 | `App.tsx`, `Record.tsx` |
| Files importing `wailsjs/go/models` types | 3 | `types.ts`, `Record.tsx`, `SettingsPanel.tsx` |
| Backend → frontend events listened | 4 | `recording-started`, `recording-ended`, `thumbnail-ready`, `toggle-palette` |
| Runtime window APIs used from UI | 2 | `WindowFullscreen`, `WindowShow` |
| Runtime logging imported but unused | 1 | `LogInfo` in `App.tsx` (import only) |
| Bound App methods never imported by UI | 3+ | `TakeAreaScreenshot`, `OpenToolsPalette`, `GetHomeDir` |

---

## Boundary data structures

These types cross the frontend/backend boundary today via generated models.
They must keep compatible JSON shapes (or be re-declared as hand-written TS
types) after migration.

| Type | Origin | Fields (JSON) | Used by |
| ---- | ------ | ------------- | ------- |
| `ScreenshotInfo` | `app.go` → `main.ScreenshotInfo` | `name`, `path`, `size`, `createdAt`, `modifiedAt`, `date`, `dateSource` | Studio gallery |
| `RecordingInfo` | `app.go` → `main.RecordingInfo` | `name`, `path`, `thumbnailName`, `thumbnailReady` | Record gallery |
| `AudioDevice` | `screencast.AudioDevice` | `name`, `description` | Recording settings |
| `SystemAudioInfo` | `screencast.SystemAudioInfo` | `supported`, `message` | Recording settings |
| `Settings` (+ nested groups) | `settings.Settings` | see settings audit | Settings panel, App shortcuts, galleries, editor defaults |
| `ResolutionPreset` | `settings.ResolutionPreset` | `value`, `label`, `width`, `height` | Settings / recording |
| `ResolutionLimits` | `settings.ResolutionLimits` | `minWidth`, `minHeight`, `maxWidth`, `maxHeight` | Settings |
| Overlay crop rect | Frontend-only → command args | `x`, `y`, `width`, `height` (ints) | Area capture complete |
| Thumbnail event payload | Backend map | `{ video, thumbnail }` | Record gallery |
| `WriteFile` payload | Frontend | path + `number[]` bytes | Editor save |

---

## Events

| Event | Direction | Emitter | Listener | Payload | Purpose | Proposed Tauri replacement | Risk |
| ----- | --------- | ------- | -------- | ------- | ------- | -------------------------- | ---- |
| `recording-started` | Backend → UI | `app.go` via `SetOnRecordingStart` after output file grows | `App.tsx` | none | Enable recording-bar timer / “live” state | `app.emit("recording-started")` / `listen` | Low |
| `recording-ended` | Backend → UI | `app.go` via `SetOnRecordingEnd` | `App.tsx` | none | Reset recording UI; return to palette | same | Low |
| `thumbnail-ready` | Backend → UI | `ListRecordings` async ffmpeg callback | `Record.tsx` | `{ video, thumbnail }` | Refresh thumbnail in gallery | same | Low |
| `toggle-palette` | Backend → UI (intended) | **No emitter in GlowSnap Go code** | `App.tsx` | none | Switch to palette | Keep listener; wire real emitter later (global shortcut / second instance) | Medium — currently dead path |

Frontend also handles in-window keyboard shortcuts (not Wails events) via
`window.addEventListener("keydown")` in `App.tsx`.

---

## Runtime APIs used by the frontend

| Frontend file | Current Wails/Go API | Purpose | Proposed Tauri replacement | Risk |
| ------------- | -------------------- | ------- | -------------------------- | ---- |
| `App.tsx` | `EventsOn` | Subscribe to backend events | `@tauri-apps/api/event` `listen` | Low |
| `App.tsx` | `WindowFullscreen` | Fullscreen for area overlay | `getCurrentWindow().setFullscreen(true)` | Medium — Wayland fullscreen + always-on-top interactions |
| `App.tsx` | `WindowShow` | Ensure window visible after overlay start | `getCurrentWindow().show()` | Low–Medium on Wayland |
| `App.tsx` | `LogInfo` | **Imported, never called** | Drop or map to `console` / Rust log | None |
| `Record.tsx` | `EventsOn("thumbnail-ready")` | Gallery thumbnail updates | `listen("thumbnail-ready", …)` | Low |
| `index.css` + components | `--wails-draggable` / `.wails-drag` / `.wails-no-drag` | Frameless window drag regions | Tauri `data-tauri-drag-region` (or CSS attribute equivalent) | Medium — must re-validate click vs drag on palette/buttons |

---

## App command map (by frontend file)

### `frontend/src/App.tsx`

| Frontend file | Current Wails/Go API | Purpose | Proposed Tauri replacement | Risk |
| ------------- | -------------------- | ------- | -------------------------- | ---- |
| `App.tsx` | `ResizeToPalette` | 520×100, unfullscreen, show, center | Custom command wrapping `Window` size/position APIs | Medium — translucent frameless + center behavior |
| `App.tsx` | `ResizeToStudio` | Maximise for gallery/editor | `maximize()` | Low |
| `App.tsx` | `ResizeToRecord` | Maximise for recordings gallery | `maximize()` | Low |
| `App.tsx` | `ResizeToSettings` | 380×460 + center | setSize + center | Medium |
| `App.tsx` | `ResizeToPreferences` | 520×640 + center | setSize + center | Medium |
| `App.tsx` | `TakeScreenshot` | Full-screen capture + post-process | `invoke("take_screenshot")` | **High** — portal/Linux capture |
| `App.tsx` | `StartPaletteAreaCapture` | Full capture → overlay URL | `invoke("start_palette_area_capture")` → `String` URL | **High** |
| `App.tsx` | `CompletePaletteAreaScreenshot(x,y,w,h)` | Crop pending capture | `invoke("complete_palette_area_screenshot", {x,y,width,height})` | High (coord mapping) |
| `App.tsx` | `CancelPaletteAreaCapture` | Delete pending capture | `invoke("cancel_palette_area_capture")` | Low |
| `App.tsx` | `StartRecording(mic, system, mouse, device)` | Start ScreenCast + GStreamer | `invoke("start_recording", …)` → path | **Critical** |
| `App.tsx` | `PauseRecording` / `ResumeRecording` | SIGSTOP/SIGCONT recorder | matching commands | High |
| `App.tsx` | `StopRecording` | Finalize MP4 | command → path | High |
| `App.tsx` | `CancelRecording` | Kill + delete output | command | High |
| `App.tsx` | `SaveMicrophone` | Persist mic name in settings | command or settings update | Low |
| `App.tsx` | `SaveRecordingDefaults` | Persist mic/system/mouse defaults | command | Low |
| `App.tsx` | `SetMicEnabled` / `SetSystemEnabled` | Live mute via `pactl` | commands | Medium |
| `App.tsx` | `GetSettings` | Load shortcuts / config | command → `Settings` | Low |

### `frontend/src/components/Studio.tsx`

| Frontend file | Current Wails/Go API | Purpose | Proposed Tauri replacement | Risk |
| ------------- | -------------------- | ------- | -------------------------- | ---- |
| `Studio.tsx` | `ListScreenshots` | Gallery listing + metadata | `invoke("list_screenshots")` | Medium — birth-time (`statx`) parity |
| `Studio.tsx` | `GetScreenshotsBaseURL` | Loopback HTTP base for `<img>` | Prefer `convertFileSrc` / asset protocol; or keep loopback | Medium |
| `Studio.tsx` | `RenameScreenshot` / `DeleteScreenshot` | File ops in save dir | FS commands | Low |
| `Studio.tsx` | `GetSettings` | Favorites / confirm-delete | settings command | Low |

### `frontend/src/components/Record.tsx`

| Frontend file | Current Wails/Go API | Purpose | Proposed Tauri replacement | Risk |
| ------------- | -------------------- | ------- | -------------------------- | ---- |
| `Record.tsx` | `ListRecordings` | MP4 list + thumbnail state | command | Medium (async thumbs) |
| `Record.tsx` | `GetRecordingsBaseURL` | Loopback URL for video/thumbs | asset protocol or loopback | Medium |
| `Record.tsx` | `GetSettings` / `UpdateSettings` | Favorites persistence | settings commands | Low |
| `Record.tsx` | `RenameRecording` / `DeleteRecording` | File + thumb + favorites cleanup | commands | Low |
| `Record.tsx` | `EventsOn("thumbnail-ready")` | Live thumb update | `listen` | Low |

### `frontend/src/components/SettingsPanel.tsx`

| Frontend file | Current Wails/Go API | Purpose | Proposed Tauri replacement | Risk |
| ------------- | -------------------- | ------- | -------------------------- | ---- |
| `SettingsPanel.tsx` | `GetSettings` / `UpdateSettings` / `ResetSettings` | Full settings CRUD | commands; keep JSON schema | Low–Medium (normalization parity) |
| `SettingsPanel.tsx` | `GetAppVersion` | About section | `app.get_version` / env | Low |
| `SettingsPanel.tsx` | `GetResolutionPresets` | Recording resolution list | command or hardcode in TS (prefer keep server-side parity) | Low |
| `SettingsPanel.tsx` | `GetCustomResolutionLimits` | Custom res validation bounds | command or shared constants | Low |
| `SettingsPanel.tsx` | `SelectDirectory` | Folder picker for save dirs | `tauri-plugin-dialog` `open({ directory: true })` | Low |

### `frontend/src/components/RecordingSettings.tsx`

| Frontend file | Current Wails/Go API | Purpose | Proposed Tauri replacement | Risk |
| ------------- | -------------------- | ------- | -------------------------- | ---- |
| `RecordingSettings.tsx` | `ListMicrophones` | Device picker | command wrapping `pactl` | Medium |
| `RecordingSettings.tsx` | `GetSystemAudioSupported` | System-audio availability | command | Medium |
| `RecordingSettings.tsx` | `GetVideosDir` | Display default path | command | Low |
| `RecordingSettings.tsx` | `GetSavedMicrophone` | Preselect device | command / settings field | Low |
| `RecordingSettings.tsx` | `GetSettings` | Defaults for toggles | settings | Low |
| `RecordingSettings.tsx` | `GetResolutionPresets` | Show resolution label | command | Low |

### `frontend/src/components/editor/Editor.tsx`

| Frontend file | Current Wails/Go API | Purpose | Proposed Tauri replacement | Risk |
| ------------- | -------------------- | ------- | -------------------------- | ---- |
| `Editor.tsx` | `SaveFileDialog` | Save edited PNG path | `tauri-plugin-dialog` `save` | Low |
| `Editor.tsx` | `WriteFile(path, bytes[])` | Write PNG bytes | `tauri-plugin-fs` write, or custom command | Medium — large arrays via IPC |
| `Editor.tsx` | `GetSettings` | Editor defaults / shortcuts | settings | Low |
| `Editor.tsx` | Browser `navigator.clipboard` + `ClipboardItem` | Copy edited image (UI path) | Keep Web API if WebView allows; else Rust clipboard helper | Medium — WebKitGTK clipboard permissions |

### `frontend/src/types/types.ts`

| Frontend file | Current Wails/Go API | Purpose | Proposed Tauri replacement | Risk |
| ------------- | -------------------- | ------- | -------------------------- | ---- |
| `types.ts` | `wailsjs/go/models` type imports | Re-export DTO types | Hand-written `src/types/backend.ts` (or generate from Rust with `specta`/similar later) | Low if shapes stable |

---

## Bound App methods not called from `frontend/src`

These exist on `App` / generated bindings but have **no import** in application
frontend source:

| API | Purpose today | Migration note | Risk if dropped |
| --- | ------------- | -------------- | --------------- |
| `TakeAreaScreenshot` | Portal interactive (`interactive=true`) area capture | Unused by palette flow (palette uses overlay). Keep as optional alternate path or deprecate explicitly | Low for UI parity; verify no external callers |
| `OpenToolsPalette` | `exec("glowsnap", "--palette")` | **No CLI `--palette` handling found in GlowSnap Go entrypoint** — likely incomplete | Unknown |
| `GetHomeDir` | `os.UserHomeDir` | Unused by UI; settings use absolute paths from backend | Low |

---

## Non-IPC frontend concerns that still touch the desktop shell

| Concern | Location | Notes for Tauri |
| ------- | -------- | --------------- |
| Frameless drag | `App.tsx` root `wails-drag`; buttons use `wails-no-drag` | Replace CSS vars with Tauri drag regions |
| Transparent / always-on-top window | `main.go` Wails options | Must be reproduced in `tauri.conf` + Linux window builder |
| Overlay fullscreen | `WindowFullscreen` + `Overlay.tsx` | Critical UX for area select |
| Image/video loading | Loopback `127.0.0.1` HTTP | Candidate for `asset://` / `convertFileSrc`; keep loopback if simpler during port |
| In-window shortcuts | `App.tsx`, `shortcut.ts` | Stay in React |
| Settings-defined “global” shortcuts | Stored in settings JSON | **Not registered as OS-level hotkeys in current Go code** (unknown if intended) |

---

## Recommended thin TS adapter layer

Do **not** rewrite components. Introduce a single adapter module, e.g.
`frontend/src/lib/desktop/` (name TBD), that:

1. Re-exports typed `invoke` wrappers matching today’s App method names.
2. Re-exports `listen` helpers for the four events.
3. Isolates window resize/fullscreen helpers.
4. Lets Vitest mocks target one module instead of `wailsjs/**`.

Acceptance for the adapter: every current `wailsjs` import in `frontend/src`
moves behind it without changing component behavior.
