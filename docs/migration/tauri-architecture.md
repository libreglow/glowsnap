# Tauri 2 Integration Architecture

Design for hosting the **existing React + TypeScript frontend** inside
Tauri 2 with a Rust backend that ports GlowSnap’s Go services.

**Constraints**

- Do not migrate UI to Rust/WASM/Leptos/Yew.
- Do not redesign the UI.
- Replace only the Wails integration layer.
- Prefer minimal plugins; prefer custom Rust where Linux portal fidelity
  matters.
- Linux-only (Wayland + X11) remains intentional.

---

## Target stack

| Layer | Choice |
| ----- | ------ |
| UI | Existing Vite + React 19 + TypeScript (Konva, Framer Motion, etc.) |
| Shell | Tauri 2 (Linux WebKitGTK webview) |
| Backend | Rust crates under `src-tauri/` |
| IPC | Tauri commands (`invoke`) + events (`emit` / `listen`) |
| Native capture | Custom Rust (zbus portals + process control), **not** a generic screen plugin |

---

## Mapping Wails concepts → Tauri

| Wails today | Tauri 2 |
| ----------- | ------- |
| `wails.Run` + `options.App` | `tauri::Builder` + `tauri.conf.json` |
| `//go:embed frontend/dist` | Tauri frontend dist integration |
| `Bind: []interface{}{app}` | `invoke_handler` + `#[tauri::command]` |
| `runtime.EventsEmit` | `AppHandle::emit` / `Window::emit` |
| `EventsOn` (frontend) | `@tauri-apps/api/event` `listen` |
| `runtime.WindowSetSize` etc. | `@tauri-apps/api/window` / Rust `WebviewWindow` |
| `OpenDirectoryDialog` / `SaveFileDialog` | `tauri-plugin-dialog` **or** raw commands |
| `runtime.SendNotification` | Prefer existing D-Bus notification service port |
| Generated `wailsjs/go/main/App` | Hand-written `frontend/src/lib/desktop/*` adapters |
| Generated `wailsjs/go/models` | Hand-written TS types mirroring Serde JSON |
| `--wails-draggable` CSS | `data-tauri-drag-region` |

---

## Window / application lifecycle

### Required window capabilities

| Capability | Current behavior | Tauri approach |
| ---------- | ---------------- | -------------- |
| Frameless | `Frameless: true` | `"decorations": false` |
| Always on top | `AlwaysOnTop: true` | `alwaysOnTop: true` / `setAlwaysOnTop` |
| Transparent | RGBA 0 + `WindowIsTranslucent` | `transparent: true` + Linux testing |
| Default size | 520×100 | `width`/`height` in config + runtime resize commands |
| Center | `WindowCenter` on mode changes | `center()` after resize |
| Maximise | Studio / Record modes | `maximize()` |
| Fullscreen | Area overlay | `setFullscreen(true)` |
| Hide/Show | Before/after capture | `hide()` / `show()` |
| Drag regions | `.wails-drag` / `.wails-no-drag` | Mark drag regions; keep interactive children excluded |

### Lifecycle hooks

| Phase | Work |
| ----- | ---- |
| Setup / run | Connect session D-Bus; construct screenshot + screencast services; ensure save dirs; start media serving strategy |
| Ready | Frontend loads; may call `GetScreenshotsBaseURL` / settings |
| Exit | Stop recorder (`Cleanup`), shut down HTTP if any, close D-Bus |

Register shutdown explicitly (Go’s `shutdown` is currently unwired in
`main.go`).

### Recommended commands for window modes

Keep the existing frontend call shape to minimize UI churn:

- `resize_to_palette`
- `resize_to_studio`
- `resize_to_record`
- `resize_to_settings`
- `resize_to_preferences`

Implement in Rust using the main `WebviewWindow` handle stored in state.

---

## Commands (invoke surface)

Group commands to match today’s `App` API. Names below are snake_case Rust
suggestions; TS adapters can camelCase to match current calls.

### Capture

| Command | Args | Returns |
| ------- | ---- | ------- |
| `take_screenshot` | – | `()` / error |
| `take_area_screenshot` | – | `()` (optional; unused by UI today) |
| `start_palette_area_capture` | – | `String` (media URL or path scheme) |
| `complete_palette_area_screenshot` | `x,y,width,height: i32` | `()` |
| `cancel_palette_area_capture` | – | `()` |

### Recording

| Command | Args | Returns |
| ------- | ---- | ------- |
| `start_recording` | mic, system, show_mouse, mic_device | output path |
| `pause_recording` / `resume_recording` | – | `()` |
| `stop_recording` | – | path |
| `cancel_recording` | – | `()` |
| `set_mic_enabled` / `set_system_enabled` | `bool` | `()` |
| `list_microphones` | – | `Vec<AudioDevice>` |
| `get_system_audio_supported` | – | `SystemAudioInfo` |
| `get_videos_dir` | – | `String` |
| `get_saved_microphone` / `save_microphone` | – | … |
| `save_recording_defaults` | three bools | `()` |

### Settings

| Command | Notes |
| ------- | ----- |
| `get_settings` / `update_settings` / `reset_settings` | Preserve JSON schema |
| `get_resolution_presets` / `get_custom_resolution_limits` | Pure data |
| `get_app_version` | From Tauri package version |
| `select_directory` | Dialog plugin or portal |

### Media library

| Command | Notes |
| ------- | ----- |
| `list_screenshots` / `rename_screenshot` / `delete_screenshot` | Include `statx` birth time when available |
| `list_recordings` / `rename_recording` / `delete_recording` | Trigger async thumbnails + events |
| `get_screenshots_base_url` / `get_recordings_base_url` | If keeping HTTP server |
| `save_file_dialog` / `write_file` | Editor export |

### Avoid unnecessary plugins

| Need | Prefer |
| ---- | ------ |
| Screenshot / ScreenCast | **Custom zbus** (required for fidelity) |
| Notifications with image | **Custom zbus** (existing behavior) |
| Clipboard image for capture post-process | Keep `wl-copy`/`xclip`/`xsel` process approach initially |
| Settings file | Custom Rust FS (atomic write) |
| GStreamer / ffmpeg / pactl | `std::process::Command` |
| Global OS hotkeys | Only if product requires; **current Go code does not register them** — see Unknown |

Reasonable plugins (optional, justified):

- `tauri-plugin-dialog` — directory/save dialogs (replaces Wails dialog helpers).
- `tauri-plugin-fs` — only if it simplifies `write_file` **and** scoped
  permissions cover dynamic save dirs; otherwise a single command is enough.
- `tauri-plugin-shell` — **avoid** for portal capture; may help `xdg-open` if
  scoped carefully.
- `tauri-plugin-notification` — skip unless it matches image-hint needs.
- `tauri-plugin-global-shortcut` — only after confirming product intent for
  true global shortcuts.

---

## Events

| Event | Emitter (Rust) | Frontend |
| ----- | -------------- | -------- |
| `recording-started` | Screencast start monitor callback | `App.tsx` |
| `recording-ended` | Screencast end callback (+ optional notify) | `App.tsx` |
| `thumbnail-ready` | Thumbnail task completion | `Record.tsx` |
| `toggle-palette` | Optional future global shortcut / second-instance | `App.tsx` (already listens) |

Keep event names identical to avoid UI rewrites.

---

## Filesystem access

| Path | Access |
| ---- | ------ |
| `~/.config/glowsnap/settings.json` | Read/write (atomic) |
| Screenshot save dir (user-configurable) | Read/write/list/rename/delete |
| Recording save dir (user-configurable) | Same + thumbnails |
| Portal temp `file://` paths | Read + rename/copy then delete |
| `~/.config/user-dirs.dirs` | Read (defaults) |

Tauri capabilities must allow these dynamically changing directories. A
capability that only allows `$HOME/Pictures/**` will break custom save dirs.
Prefer Rust-side FS in commands (trusted backend) over broad frontend FS
permissions.

---

## File dialogs

| UI action | API |
| --------- | --- |
| Pick save directory (settings) | Dialog plugin `open({ directory: true })` via command |
| Save edited PNG | Dialog plugin `save` with `*.png` filter |

Keep wrappers as `select_directory` / `save_file_dialog` so
`SettingsPanel` / `Editor` stay unchanged behind the adapter.

---

## Clipboard

Two paths today:

1. **Post-capture (backend):** image bytes piped to CLI tools.
2. **Editor copy (frontend):** `navigator.clipboard` + `ClipboardItem`.

Tauri plan:

1. Port backend CLI approach first (known Linux behavior).
2. Re-test editor Web clipboard under Tauri’s WebKitGTK; if blocked, add a
   Rust command `copy_image_png(bytes)` using the same CLI tools or a small
   Wayland/X11 clipboard crate — only after evidence of failure.

---

## Notifications

Port `services/notification` to Rust (zbus). Use it for screenshot
notifications. For recording-end, call the same service instead of a
framework helper (today mixes Wails + custom).

---

## Global shortcuts

**Evidence from source:**

- Settings store shortcut strings and `customShortcuts`.
- Frontend handles shortcuts **inside the focused window**.
- `toggle-palette` event has **no backend emitter**.
- No Go global hotkey registration found.

**Plan:** Phase 1 — preserve in-window shortcuts only.  
Phase later — if product requires system-wide hotkeys, add
`tauri-plugin-global-shortcut` and emit `toggle-palette` / invoke capture
commands. Do not invent behavior during the framework switch.

---

## Application settings

Port `services/settings` with Serde + identical JSON keys so
`~/.config/glowsnap/settings.json` remains compatible.

Expose get/update/reset commands. Keep normalization rules (delay clamp,
resolution validation, legacy `quality` migration) for existing users.

---

## Frontend preservation rules

Must remain TypeScript/React (no ports):

- `src/App.tsx`
- `src/components/**` including `editor/`, `settings/`, `ui/`
- `src/lib/**` including hooks
- `src/main.tsx`

Allowed changes only:

1. Replace `wailsjs/**` imports with `src/lib/desktop/**` adapters.
2. Replace `--wails-draggable` CSS with Tauri drag attributes/classes.
3. Update Vitest mocks (`tests/frontend/test-support/wails.ts` → desktop
   mocks).
4. Build config: Vite still builds the UI; Tauri loads the dist.

Keep dependencies: React, Konva, react-konva, Framer Motion, Lucide, Base UI /
shadcn stack, Tailwind — unless a separate evidence-based reason appears
(none identified in this audit).

---

## Capabilities / security sketch (Linux)

Minimum conceptual allowlist:

- Core window APIs used above.
- Events to/from webview.
- Dialogs for directory/save.
- Optional shell scope for `xdg-open`, `wl-copy`, `xclip`, `xsel`,
  `gst-launch-1.0`, `pactl`, `ffmpeg` **or** invoke them only from Rust
  (preferred — no frontend shell).

Flatpak (existing) already needs portal + notifications + pictures/videos;
recording may need additional PipeWire device permissions — **verify** during
port (unknown whether current Flatpak recording fully works for all users).

---

## Suggested crate boundaries (Rust)

| Crate / module | Ports |
| -------------- | ----- |
| `glowsnap_settings` | `services/settings` |
| `glowsnap_notification` | `services/notification` |
| `glowsnap_screenshot` | `services/screenshot` |
| `glowsnap_screencast` | `services/screencast` (+ recorder/audio/paths/thumbnail) |
| `glowsnap` (tauri app) | `app.go` / `main.go` orchestration |

Keep services free of Tauri types; only the command layer talks to windows
and events — same rule as today’s “services must not import Wails.”

---

## Media URL strategy

**Default recommendation for early phases:** keep the loopback HTTP file
server in Rust to preserve `<img>` / `<video>` URLs and CORS behavior.

**Later optimization:** switch to Tauri-safe local URL conversion once save
dirs and CSP are proven.

---

## Testing strategy under Tauri

| Layer | Approach |
| ----- | -------- |
| Settings / crop / pipeline args / pactl parse | Rust unit tests ported from Go tests |
| Commands | Integration tests with mocked services |
| Frontend | Vitest against desktop adapter mocks |
| Capture | Manual DE matrix in `capture-architecture.md` |
| CI | Extend scripts analogous to `./test.sh` (do not invent parallel systems) |
