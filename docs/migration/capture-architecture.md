# Capture Architecture (Screenshot + Screencast)

Deep audit of how GlowSnap captures screenshots and records the screen today.
This is the highest-risk area of the Tauri/Rust migration.

**Rule for migration:** Do not delete or replace this design until a verified
replacement exists for every supported environment (Wayland + X11, major
portal backends).

---

## Executive finding

GlowSnap does **not** implement direct framebuffer capture via X11 APIs
(`XGetImage`, XComposite, etc.) or compositor-specific Wayland protocols
in application code.

All capture goes through **XDG Desktop Portal** over the session D-Bus:

| Feature | Portal interface | After portal |
| ------- | ---------------- | ------------ |
| Screenshots | `org.freedesktop.portal.Screenshot` | File move/copy + optional crop |
| Screen recording | `org.freedesktop.portal.ScreenCast` | PipeWire node → GStreamer encode |

This is why the same code path is intended to work on **both Wayland and
X11**, provided a working `xdg-desktop-portal` + DE backend is present.

Evidence: `services/screenshot/screenshot.go`, `services/screencast/screencast.go`,
`docs/developer/linux-integration.md`, Flatpak `--talk-name=org.freedesktop.portal.Desktop`.

---

## Environment matrix (what the code assumes)

| Concern | What the code does | Verified in-repo? |
| ------- | ------------------ | ----------------- |
| Wayland capture | Portal backends grant access; no direct wlroots/wlr-screencopy | Documented intent; **no automated DE test** |
| X11 capture | Same portal APIs (not raw X11 grab) | Documented intent; **no automated DE test** |
| Missing portal | Calls fail with D-Bus / rejection errors | User docs for code 2 |
| Nested/TTY session | Expected to fail | Troubleshooting docs |

**Unknown without runtime verification:** exact behavior per DE
(GNOME/KDE/Sway/Hyprland), multi-monitor crop coordinate accuracy, and
whether empty parent window handles are accepted on each compositor.

---

## Screenshot architecture

### Components

```text
UI (Palette / Overlay)
  → App.TakeScreenshot / StartPaletteAreaCapture / Complete… / Cancel…
    → screenshot.Service (D-Bus Screenshot portal)
      → file in ScreenshotSaveDir
    → app.postProcessCapture (clipboard / xdg-open / notification)
```

### Portal call details (`commonCapture`)

Bus: `org.freedesktop.portal.Desktop`  
Path: `/org/freedesktop/portal/desktop`  
Method: `org.freedesktop.portal.Screenshot.Screenshot`

Arguments:

1. Parent window identifier: **`""` (empty string)** — see risk below.
2. Options map:
   - `handle_token`: `glowsnap_<unixnano>`
   - `interactive`: `false` (full) or `true` (portal UI area)
   - `include_cursor`: from `settings.Screenshot.ShowMouseByDefault`

Async completion:

1. AddMatch on `org.freedesktop.portal.Request` / `Response` for handle path.
2. Wait up to **30 seconds**.
3. Response code `0` = success; `1` = user cancel; other = rejection.
4. Read `uri` (`file://…`), rename into save dir, else copy+delete.

Filename: `buildScreenshotName(pattern)+".png"` with `{date}` →
`2006-01-02_15-04-05`, illegal path chars sanitized.

### Two area-capture modes

| Mode | Entry point | Mechanism | Used by UI? |
| ---- | ----------- | --------- | ----------- |
| Portal interactive | `CaptureArea` / `TakeAreaScreenshot` | Portal `interactive=true` | **No** frontend import found |
| In-app overlay | `StartPaletteAreaCapture` → `Overlay` → `CompletePaletteAreaScreenshot` | Full portal capture + React overlay + `CropRegion` | **Yes** (Palette) |

#### Overlay flow (production UI path)

1. Optional delay (`DelaySeconds`).
2. Optionally hide window (`HidePanelBeforeCapture` + 250ms).
3. `CaptureFullScreen()` via portal.
4. Store pending path under `overlayMu`.
5. Return `screenshotsURL + "/" + basename` to frontend.
6. Frontend: `mode=overlay`, `WindowFullscreen()`, `WindowShow()`.
7. User drags rect in `Overlay.tsx` (maps display coords → image pixels).
8. Complete: `CropRegion(path, x, y, w, h)` PNG in place + post-process.
9. Cancel: `os.Remove(pending)`.

### Cursor (screenshots)

Portal option `include_cursor` only. Compositor may ignore (documented in
user troubleshooting).

### Multi-monitor (screenshots)

- **Full capture:** portal returns whatever the backend defines as “screenshot”
  (often all monitors stitched, sometimes active only — **DE-dependent,
  not encoded in GlowSnap**).
- **Overlay crop:** operates in **image pixel space** of whatever image the
  portal returned. Correctness depends on portal image geometry matching what
  the fullscreen overlay displays.
- **Portal interactive area:** user selects region in portal UI; GlowSnap does
  not interpret monitor layout.

### Permissions / session handling (screenshots)

- One-shot Request objects; no long-lived Screenshot session.
- No `persist_mode` for screenshots.
- User cancellation is a first-class error (`response == 1`).

### Post-capture

| Setting | Action |
| ------- | ------ |
| `CopyToClipboard` | Pipe file to first available of `wl-copy`, `xclip`, `xsel` |
| `OpenAfterCapture` | `xdg-open <path>` |
| `NotifyOnCapture` | `notification.Send` with image hints |

Clipboard tools are session-specific (Wayland vs X11). The code tries tools
in order; presence of a binary does not guarantee success on the wrong
session type.

### Error handling / cancellation

| Case | Behavior |
| ---- | -------- |
| No D-Bus | Service returns error; App logs |
| Timeout 30s | Error |
| User cancel | Error string `screenshot cancelled by user` |
| Overlay cancel | Deletes pending file |
| Crop invalid / OOB | Error; pending path already consumed on complete |

---

## Screencast / recording architecture

### Components

```text
UI (RecordingSettings → RecordingBar)
  → App.Start/Pause/Resume/Stop/Cancel/SetMic/SetSystem…
    → ScreenCastService
         ├─ Portal ScreenCast session (source + PipeWire nodes)
         └─ gstLauncher (gst-launch-1.0 process)
    → Events: recording-started / recording-ended
```

### Portal session flow

Interface: `org.freedesktop.portal.ScreenCast`  
(Not `ScreenRecorder` — some older docs/skills use that name incorrectly.)

1. **CreateSession**  
   Options: `handle_token`, `session_handle_token`, `persist_mode=2`  
   Wait Response ≤ **10s** → `session_handle`.

2. **SelectSources(session)**  
   Options:
   - `types = 1|2` (monitor | window)
   - `multiple = false`
   - `cursor_mode` = embedded(2) or hidden(1) if `AvailableCursorModes` allows  
   Wait Response ≤ **30s** (user picks source in portal UI).

3. **Start(session, parent="", options)**  
   Parent window again **empty string**.  
   Wait Response ≤ **10s** → `streams` array.

4. Parse streams → find first with `media_type == 1` (video) → PipeWire
   **node id**.

5. Start GStreamer with that node; then Close session on finish/error paths.

### PipeWire

- Video frames come from the portal-exported PipeWire node.
- GStreamer element: `pipewiresrc path=<nodeId>`.
- GlowSnap does not talk to PipeWire directly except through GStreamer.

### Audio

| Source | Discovery | Capture | Live mute |
| ------ | --------- | ------- | --------- |
| Microphone | `pactl list sources` (exclude `.monitor`); default via `get-default-source` | `pulsesrc device=<name>` | `pactl set-source-mute` |
| System audio | Default sink + `.monitor` source | same | same |

Notes:

- Mic/system toggles **always add devices to the pipeline when available**;
  initial mute state follows UI booleans. Live toggles mute sources rather
  than rebuilding the pipeline.
- Requires `pactl` (PulseAudio or PipeWire’s Pulse compatibility).
- Dual sources use `audiomixer` then `avenc_aac` into `mp4mux`.

### Encoding / export

Pipeline (simplified):

```text
pipewiresrc → videoconvert → videoscale(add-borders) → caps(WxH)
  → videoconvert → openh264enc → h264parse → queue → mp4mux → filesink
[+ pulsesrc… → avenc_aac → mux]
```

Output: `screencast_<date>.mp4` under `RecordingSaveDir()` (default XDG
Videos/Screencasts).

Resolution/bitrate chosen from settings presets or custom even dimensions
(16×16–3840×2160); bitrate scales with pixel count in `encodingProfileForSize`.

### Region selection (recording)

**Portal source picker only** (monitor or window). There is no GlowSnap
in-app rectangle selector for recording. “Area record” in user-facing docs
means the portal’s own selection UI, not the screenshot Overlay.

### Multi-monitor (recording)

`multiple=false` → user selects **one** monitor or window. GlowSnap does not
stitch displays itself.

### Cursor (recording)

Portal `cursor_mode` only (embedded vs hidden). No software cursor overlay.

### Pause / resume / stop / cancel

| Action | Mechanism |
| ------ | --------- |
| Pause | `SIGSTOP` to `gst-launch-1.0` |
| Resume | `SIGCONT` |
| Stop | If paused, SIGCONT + brief sleep; then `os.Interrupt`; wait ≤5s else kill |
| Cancel | `Kill`; wait ≤2s; delete output file |
| Cleanup (shutdown) | Cancel + delete |

`recording-started` is emitted when the output file size grows (poll 50ms,
timeout 30s), not merely when the process starts.

### Permissions / session handling (recording)

- Long-lived portal Session until Close.
- `persist_mode=2` requests permission persistence (exact UX is
  portal-backend-specific — **runtime-unknown in this audit**).
- Single active recording enforced via channel semaphore + `recording` flag.
- Stale session closed before new start.

### Error handling

| Case | Behavior |
| ---- | -------- |
| Already recording | Error |
| Portal step fails | Close session; return error |
| No video stream | Error after Start |
| gst-launch fails to start | Close session; error |
| Unexpected gst exit | Logged; `recording-ended` still fired |
| Thumbnail ffmpeg missing | Thumbnail stays not-ready; verbose log |

---

## Parent window handle — shared risk

Both Screenshot and ScreenCast Start pass **empty parent window**:

```go
portalObj.Call("…Screenshot…", 0, "", options)
portal.Call("…ScreenCast.Start", 0, sessionHandle, "", startOptions)
```

On many Wayland setups, portals expect an XDG Foreign / window handle so the
dialog associates with the app. Current Wails app may still work on some DEs
via heuristics; **this must be re-validated under Tauri** and ideally fixed by
passing a real handle if the Rust stack can obtain one.

Status: **known fragile design; environment-dependent; do not regress.**

---

## Serving captured media to the UI

`App.startup` serves:

| URL prefix | Directory |
| ---------- | --------- |
| `http://127.0.0.1:<port>/` | Screenshot save dir |
| `http://127.0.0.1:<port>/recordings/` | Recording save dir |

CORS `*`. Frontend uses base URLs from `GetScreenshotsBaseURL` /
`GetRecordingsBaseURL`.

Migration options (choose with evidence):

1. Keep loopback HTTP in Rust (lowest behavioral change).
2. Use Tauri asset / `convertFileSrc` for local files (fewer sockets; need
   allowlist of save dirs that can change at runtime).

---

## What must remain true after migration

1. Screenshots and recordings still go through **XDG Desktop Portal**, not
   raw X11 grabs, unless a separate, tested fallback is explicitly added
   **and** Wayland continues to use portals.
2. Recording still consumes the portal’s **PipeWire** node (or a verified
   successor API).
3. Audio discovery/mute remains compatible with PipeWire/Pulse (`pactl` or
   equivalent proven API).
4. Overlay area capture continues to crop in image space after a full
   capture (or is replaced only after overlay UX is re-proven).
5. Encoding still produces playable H.264+AAC MP4 (or a deliberate format
   change with UI/docs updates).
6. Cancellation deletes incomplete recordings; stop finalizes files.
7. Portal timeouts and user-cancel paths remain user-visible failures, not
   hangs.

---

## Replacement strategy gate (acceptance before deleting Go capture)

Do **not** remove Go capture code until each row is checked on real hardware:

| Environment | Screenshot full | Screenshot overlay crop | Record monitor | Record window | Mic | System audio | Cursor on/off |
| ----------- | --------------- | ----------------------- | -------------- | ------------- | --- | ------------ | ------------- |
| GNOME Wayland | ☐ | ☐ | ☐ | ☐ | ☐ | ☐ | ☐ |
| KDE Wayland | ☐ | ☐ | ☐ | ☐ | ☐ | ☐ | ☐ |
| wlroots Wayland (e.g. Sway) | ☐ | ☐ | ☐ | ☐ | ☐ | ☐ | ☐ |
| X11 session (any major DE) | ☐ | ☐ | ☐ | ☐ | ☐ | ☐ | ☐ |
| Flatpak (if supported) | ☐ | ☐ | ☐ | ☐ | ☐ | ☐ | ☐ |

Unknown cells must stay marked unknown until tested — never assumed.
