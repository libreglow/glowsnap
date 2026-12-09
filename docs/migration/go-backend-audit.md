# Go Backend Audit

Audit of GlowSnap’s own application backend for the Tauri 2 + Rust migration.
**Does not analyze `third_party/wails/` as application functionality.**

## Layer overview

| Layer | Files | Role | Wails coupling |
| ----- | ----- | ---- | -------------- |
| Entry | `main.go` | Embed assets, configure window, bind `App` | Entirely Wails |
| Bridge | `app.go` | Orchestration + exported UI API | Heavy Wails `runtime.*` |
| Services | `services/*` | Capture, recording, settings, notifications | **None** (plain Go) |
| Tests | `tests/backend/**` (symlinked into packages) | Unit/integration-ish coverage | Minimal |

Intended future Rust layout (conceptual only — not created yet):

```text
src-tauri/
  src/
    main.rs / lib.rs          # Tauri setup (replaces main.go)
    app/commands.rs           # invoke handlers (replaces app.go exports)
    services/
      settings/
      screenshot/
      screencast/
      notification/
```

---

## `main.go`

### Responsibilities

- Embed `frontend/dist` and `build/appicon.png`.
- Construct `App` and call `wails.Run` with Linux window options.

### Notable options (must be recreated in Tauri)

| Option | Value | Why it matters |
| ------ | ----- | -------------- |
| Title | `Glowsnap` | Window title |
| Size | 520×100 | Palette default |
| Frameless | true | Custom chrome |
| AlwaysOnTop | true | Palette UX |
| BackgroundColour | RGBA 0,0,0,0 | Transparency |
| Linux.WindowIsTranslucent | true | Blur/translucent UI |
| Linux.WebviewGpuPolicy | Always | GPU webview |
| OnStartup | `app.startup` | D-Bus, services, HTTP server |
| Bind | `app` | Exported methods |

### Gaps / notes

- `App.shutdown` exists but is **not** wired as `OnShutdown` in `main.go`
  (documented in `docs/developer/architecture.md`). Migration should register
  an explicit teardown hook.
- No CLI argument handling for `--palette` despite `OpenToolsPalette`.

### Required Rust equivalent

- Tauri app builder + Linux window config (transparent, decorations off,
  always-on-top).
- Asset serving of the Vite-built frontend.
- Startup hook for D-Bus session bus + services + media file serving.

### Migration risks

- **High:** Frameless + translucent + always-on-top parity on Wayland vs X11
  under GTK/WebKit used by Tauri Linux.
- Medium: icon / ProgramName branding in desktop environments.

---

## `app.go` (bridge)

### Responsibilities

1. Hold shared state: D-Bus conn, screenshot/screencast services, loopback HTTP
   URLs/dirs, pending overlay path.
2. Expose ~40 methods to the frontend (see `frontend-backend-map.md`).
3. Window resize/show/hide/maximise/fullscreen orchestration via Wails runtime.
4. Post-process screenshots: clipboard (`wl-copy`/`xclip`/`xsel`), `xdg-open`,
   notifications.
5. Serve screenshots/recordings over `127.0.0.1:<ephemeral>`.
6. Emit events: `recording-started`, `recording-ended`, `thumbnail-ready`.
7. Optionally send Wails notification on recording end.

### Public surface (exported methods)

Window: `ResizeToPalette`, `ResizeToSettings`, `ResizeToPreferences`,
`ResizeToStudio`, `ResizeToRecord`, `OpenToolsPalette`

Capture: `TakeScreenshot`, `TakeAreaScreenshot`, `StartPaletteAreaCapture`,
`CompletePaletteAreaScreenshot`, `CancelPaletteAreaCapture`

Recording: `StartRecording`, `PauseRecording`, `ResumeRecording`,
`StopRecording`, `CancelRecording`, `SetMicEnabled`, `SetSystemEnabled`,
`SaveRecordingDefaults`, `SaveMicrophone`, `GetSavedMicrophone`,
`ListMicrophones`, `GetSystemAudioSupported`, `GetVideosDir`

Settings: `GetSettings`, `UpdateSettings`, `ResetSettings`,
`GetResolutionPresets`, `GetCustomResolutionLimits`, `GetAppVersion`,
`GetHomeDir`, `SelectDirectory`

Media files: `ListScreenshots`, `GetScreenshotsBaseURL`, `RenameScreenshot`,
`DeleteScreenshot`, `ListRecordings`, `GetRecordingsBaseURL`,
`RenameRecording`, `DeleteRecording`, `SaveFileDialog`, `WriteFile`

### Dependencies

- `services/screenshot`, `screencast`, `settings`, `notification`
- `github.com/godbus/dbus/v5`
- `github.com/wailsapp/wails/v2/pkg/runtime` (**Wails-specific**)
- `golang.org/x/sys/unix` (`Statx` birth time)
- stdlib: `net/http`, `os/exec`, `sync`, etc.

### OS interactions

| Interaction | Mechanism |
| ----------- | --------- |
| Session D-Bus | `dbus.SessionBus()` |
| Hide/show window around capture | Wails `WindowHide`/`WindowShow` |
| Clipboard image | External CLI tools |
| Open file | `xdg-open` |
| Notifications | Custom D-Bus **and** Wails `SendNotification` (recording end) |
| File birth time | `unix.Statx` |
| Loopback HTTP | `127.0.0.1:0` file server |

### Wails-specific code

All `runtime.Window*`, `runtime.EventsEmit`, `runtime.Log*`,
`runtime.OpenDirectoryDialog`, `runtime.SaveFileDialog`,
`runtime.SendNotification` calls.

### Existing tests (`tests/backend/app_test.go`)

- `TestListScreenshotsMetadata`
- `TestListScreenshotsEmptyNeverNil`
- `TestRenameRecordingRenamesVideoAndThumbnail`
- `TestRenameRecordingFailsForMissingFile`

Does **not** cover portal capture, window APIs, or HTTP server lifecycle.

### Required Rust equivalent

- Tauri command module mirroring the method table.
- Managed state (`AppState`) with Mutex/Arc equivalents.
- Event emission via Tauri’s event system.
- Dialogs via Tauri dialog plugin or raw portal dialogs.
- Explicit shutdown: stop HTTP (or asset protocol), cancel recorder, close D-Bus.

### Migration risks

- **High:** Splitting orchestration cleanly while preserving race guards
  (`overlayMu`, recorder single-flight).
- Medium: dual notification paths (custom D-Bus vs Wails helper).
- Medium: `WriteFile` with large byte arrays over IPC.
- Low: version string injection (`appVersion`).

---

## `services/settings`

### Responsibilities

- Define settings schema (`General`, `Screenshot`, `Recording`, `Editor`,
  `Advanced`, `Shortcuts`, `CustomShortcuts`, `Favorites`).
- Defaults, merge-with-defaults on load, normalize/clamp, atomic save.
- Resolution presets + custom resolution validation.
- XDG user-dirs for default Videos path (`~/.config/user-dirs.dirs`).
- Persist at `~/.config/glowsnap/settings.json`.

### Public functions / types

`Defaults`, `DefaultShortcuts`, `Load`, `Save`, `ResetToDefaults`,
`ScreenshotSaveDir`, `RecordingSaveDir`, `DefaultScreenshotSaveDir`,
`DefaultRecordingSaveDir`, `SupportedResolutions`, `CustomResolutionLimits`,
`OutputDimensions`, `ValidateCustomResolution`, `NormalizeCustomResolution`,
plus helpers for legacy `quality` → resolution migration.

### Dependencies

stdlib only (`encoding/json`, `os`, `path/filepath`, `strings`).

### OS interactions

- Read/write `~/.config/glowsnap/settings.json` (tmp + rename).
- Read `~/.config/user-dirs.dirs` for `XDG_VIDEOS_DIR`.
- Expand `~/` paths.

### Wails-specific code

None.

### Existing tests

Extensive coverage in `tests/backend/services/settings/settings_test.go`
(presets, validation, normalize, legacy migration, save/load round-trips).

### Required Rust equivalent

- Serde structs with identical JSON field names.
- Same merge/normalize semantics (preserve user files across versions).
- Atomic write (`settings.json.tmp` → rename).

### Migration risks

- **Medium:** Subtle mergeDefaults presence-detection must match or users lose
  intentional `false`/`0` values.
- Low: path normalization edge cases (`~`, relative paths).

---

## `services/notification`

### Responsibilities

- Send desktop notifications via `org.freedesktop.Notifications.Notify`.
- Optionally attach image (`image-path` + `image-data` hints), scaling large
  images down to 1024px longest side.

### Public functions

`Send(conn, title, body, imagePath)`.

### Dependencies

`godbus/dbus/v5`, `services/settings` (app name), image stdlib.

### OS interactions

Session bus Notifications interface; 10s send timeout.

### Wails-specific code

None. (Recording-end notification in `app.go` uses Wails separately.)

### Existing tests

Image data / hints / scaling unit tests (no live D-Bus required for most).

### Required Rust equivalent

- zbus (or similar) Notifications client, or Tauri notification plugin **if**
  it supports image hints on Linux equivalently.
- Prefer keeping custom D-Bus path for screenshot-with-preview parity.

### Migration risks

- Medium: Tauri plugin may not match image hint behavior → keep custom impl.
- Low: timeout / fallback when image decode fails (already falls back to text).

---

## `services/screenshot`

### Responsibilities

- Call **XDG Desktop Portal** `org.freedesktop.portal.Screenshot.Screenshot`.
- Full capture (`interactive=false`) and portal-interactive area
  (`interactive=true`).
- Build sanitized filenames from pattern (`screenshot_{date}`).
- Move/copy portal temp URI into configured save directory as PNG.
- Crop region in place for palette overlay workflow.

### Public API

`NewService`, `CaptureFullScreen`, `CaptureArea`, `CropRegion`,
(internal) `commonCapture`, `buildScreenshotName`.

### Dependencies

`godbus/dbus/v5`, `services/settings`, image/png stdlib.

### OS interactions

| Step | Detail |
| ---- | ------ |
| D-Bus portal call | Empty parent window handle `""` |
| Options | `handle_token`, `interactive`, `include_cursor` |
| Async response | Match `Request.Response` signal, **30s** timeout |
| Result | `file://` URI → rename or copy |
| Crop | Decode image, intersect rect, re-encode PNG |

### Wails-specific code

None.

### Existing tests

Filename sanitization, D-Bus-nil guard, crop success/failure cases.
**No live portal integration test.**

### Required Rust equivalent

- zbus portal Screenshot client with identical options and timeouts.
- Image crop (image crate) writing PNG.
- Filename builder parity.

### Migration risks

- **Critical:** Portal parent window handle currently empty — Wayland portals
  often require a valid window identifier; behavior may already be fragile and
  must be verified under Tauri’s windowing.
- **High:** Must not replace with raw X11 APIs; portal is the supported path
  for Wayland **and** X11 in this app.
- Medium: multi-monitor geometry of returned image vs overlay crop coords.

See `capture-architecture.md` for full detail.

---

## `services/screencast`

### Responsibilities

- Portal **ScreenCast** session lifecycle: CreateSession → SelectSources →
  Start → Close.
- Launch `gst-launch-1.0` pipeline consuming PipeWire node
  (`pipewiresrc`) + optional Pulse/PipeWire audio (`pulsesrc` via `pactl`).
- Pause/resume via `SIGSTOP`/`SIGCONT`; stop via interrupt; cancel via kill.
- Audio device discovery and live mute.
- Output path naming; async ffmpeg thumbnails.

### Files

| File | Role |
| ---- | ---- |
| `screencast.go` | Portal session + service state machine |
| `recorder.go` | GStreamer launcher + pipeline args + encoding profiles |
| `audio.go` | `pactl` mic/system discovery + mute |
| `paths.go` | Output directory / filename |
| `settings.go` | Thin settings helpers for mic/defaults |
| `thumbnail.go` | ffmpeg thumbnail generation |

### Public API (service)

`NewScreenCastService`, `StartRecording`, `PauseRecording`, `ResumeRecording`,
`StopRecording`, `CancelRecording`, `Cleanup`, `SetMicEnabled`,
`SetSystemEnabled`, `SetOnRecordingStart`, `SetOnRecordingEnd`,
plus package funcs: `ListMicrophones`, `GetSystemAudioInfo`,
`DefaultMicrophone`, `SystemAudioDevice`, `VideosDir`, `NewOutputPath`,
`GenerateThumbnailAsync`, `ThumbnailExists`, `SaveMicrophone`,
`SaveRecordingDefaults`, etc.

### Dependencies

`godbus/dbus/v5`, `services/settings`, external binaries:
`gst-launch-1.0`, `pactl`, `ffmpeg`.

### OS interactions

| Concern | Implementation |
| ------- | -------------- |
| Source selection | Portal UI (`types` = monitor\|window, `multiple=false`) |
| Cursor | Portal `cursor_mode` hidden(1)/embedded(2) if available |
| Persist | `persist_mode=2` on CreateSession |
| Video | PipeWire node id → `pipewiresrc path=<id>` |
| Audio | `pulsesrc device=…`; mute via `pactl set-source-mute` |
| Encode | `openh264enc` + `mp4mux` + `avenc_aac` |
| Scale | `videoscale` to configured resolution |
| Thumbnails | `ffmpeg -ss 1` then fallback `-ss 0` |

### Wails-specific code

None (callbacks invoked from `app.go` emit Wails events).

### Existing tests

Pipeline arg construction, resolution/bitrate profiles, audio parsing with
fake `pactl`, paths, thumbnails, capture-start monitor.
**No live portal or real GStreamer integration test in CI.**

### Required Rust equivalent

- zbus ScreenCast portal client (same session steps).
- Process supervisor for `gst-launch-1.0` with signal control.
- `pactl` / ffmpeg wrappers with identical CLI contracts.
- Single-flight recording lock.

### Migration risks

- **Critical:** End-to-end recording on GNOME/KDE/wlroots + X11 sessions.
- **High:** GStreamer plugin availability (`openh264enc`, `pipewiresrc`,
  `avenc_aac`) in packaged environments (Flatpak especially).
- High: pause/resume via process signals (timestamp gaps, audio sync).
- Medium: `persist_mode` / permission reuse semantics across DEs.
- Medium: Flatpak needs PipeWire + portal permissions beyond current manifest
  (verify device access for `pipewiresrc` / Pulse).

See `capture-architecture.md`.

---

## Cross-cutting backend observations

1. **Services are already framework-agnostic** — good Rust port candidates.
2. **Capture is 100% portal-based** — no libX11 / XGetImage / grim-only path
   in application code.
3. **External process dependencies** (`gst-launch-1.0`, `pactl`, `ffmpeg`,
   clipboard CLIs, `xdg-open`) are part of the product contract; Rust should
   keep them unless a verified replacement exists per environment.
4. **Test gap:** portal and live capture are not automated; migration must add
   manual DE matrices and, where possible, mocked D-Bus tests.
5. Naming note: some docs/skills say “ScreenRecorder”; **code uses
   `org.freedesktop.portal.ScreenCast`**.
