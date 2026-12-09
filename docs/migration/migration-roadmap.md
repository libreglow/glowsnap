# Migration Roadmap — Wails/Go → Tauri 2/Rust

Phased plan prioritizing **working functionality over migration speed**.
Audit complete; **implementation awaits explicit approval**.

Related docs:

- `frontend-backend-map.md`
- `go-backend-audit.md`
- `capture-architecture.md`
- `tauri-architecture.md`

---

## Guiding principles

1. React/TypeScript UI stays; only the desktop bridge changes.
2. Keep Go portal capture until Rust capture passes the environment gate.
3. Prefer dual-run / feature flags over big-bang cutovers when feasible.
4. Port `services/` before deleting them; keep JSON settings compatible.
5. Every phase has tests + acceptance + rollback.

---

## Priority order (summary)

| Priority | Phase | Why first |
| -------- | ----- | --------- |
| P0 | 0 — Scaffold + adapter seam | Unblocks all work without breaking Wails |
| P0 | 1 — Settings + notifications | Pure logic; low risk; needed by everything |
| P1 | 2 — Window shell + dialogs + media serving | App must host UI before capture |
| P1 | 3 — Media library + editor file I/O | Studio/Record usable without capture |
| **P0 critical** | 4 — Screenshot portal + overlay | Core product |
| **P0 critical** | 5 — Screencast portal + GStreamer + audio | Core product |
| P2 | 6 — Packaging, Flatpak, CI, remove Wails | Only after capture gate passes |
| P3 | 7 — Optional polish (global shortcuts, asset URLs) | Not required for parity |

---

## Phase 0 — Integration seam (no behavior change)

**Goal:** Introduce a frontend desktop adapter that still calls Wails, so later
phases swap backends without rewriting components again.

### Files affected

- Add `frontend/src/lib/desktop/**` (wrappers).
- Update imports in: `App.tsx`, `Studio.tsx`, `Record.tsx`, `SettingsPanel.tsx`,
  `RecordingSettings.tsx`, `Editor.tsx`, `types/types.ts`.
- Update `tests/frontend/test-support/wails.ts` (or sibling mock) to target
  the adapter.
- Docs only under `docs/migration/` (this set).

### Features affected

None user-visible if wrappers are 1:1.

### Dependencies

None new (still Wails).

### Required tests

- `./test.sh frontend` — all existing Vitest suites green with mocks moved.
- `./test.sh backend` unchanged.

### Acceptance criteria

- Zero remaining `wailsjs` imports from feature components (only adapter may
  import Wails, or types re-exported).
- App behaves identically under Wails.

### Rollback

Delete adapter and restore direct `wailsjs` imports (git revert).

---

## Phase 1 — Rust settings + notifications libraries

**Goal:** Port plain services that have no portal dependency.

### Files affected

- New Rust modules (when approved): settings + notification crates/modules.
- Later: Tauri commands `get_settings`, `update_settings`, `reset_settings`,
  notification helper used by capture post-process.
- Go `services/settings`, `services/notification` remain until cutover.

### Features affected

Settings load/save/reset; notification sending (once wired).

### Dependencies

Serde, zbus (notifications). No Tauri requirement to unit-test libraries.

### Required tests

- Port Go settings tests (merge, normalize, legacy quality, round-trip).
- Port notification image/hint unit tests.
- Golden: load an existing `settings.json` fixture unchanged.

### Acceptance criteria

- Bit-compatible JSON field names with `~/.config/glowsnap/settings.json`.
- Atomic tmp+rename save preserved.
- Notification image hints still constructed for PNG screenshots.

### Rollback

Keep using Go services; Rust crates unused.

---

## Phase 2 — Tauri application shell (host UI)

**Goal:** Boot the existing frontend inside Tauri with window mode resizing,
transparency/frameless/always-on-top, drag regions, and lifecycle hooks.

### Files affected

- New `src-tauri/` (Tauri 2 project) — **only after approval**.
- `frontend` Vite config / env as required by Tauri.
- CSS: replace `--wails-draggable` with Tauri drag region attributes.
- Build scripts eventually; Phase 2 may keep Wails scripts intact.

### Features affected

Window chrome, mode switching sizes, hide/show, fullscreen overlay shell
(without necessarily finishing capture).

### Dependencies

Tauri 2 Linux WebKitGTK stack; system packages similar to current WebKitGTK
needs (exact set TBD during scaffolding — mark unknown until verified).

### Required tests

- Manual: palette/settings/studio/record/preferences sizes.
- Manual: frameless drag vs button clicks.
- Manual: Wayland + X11 show/hide/fullscreen.
- Frontend unit tests still pass against mocks.

### Acceptance criteria

- React app loads in Tauri window.
- All `ResizeTo*` behaviors match Wails within reasonable pixel tolerance.
- Always-on-top + transparency acceptable on at least one Wayland and one X11
  session (document gaps).

### Rollback

Continue shipping Wails binary; Tauri tree stays experimental branch.

---

## Phase 3 — Dialogs, media HTTP (or asset URLs), library + editor I/O

**Goal:** Studio/Record galleries and editor save work on Tauri without live
capture.

### Files affected

- Rust ports of list/rename/delete screenshot & recording helpers from
  `app.go`.
- Loopback HTTP server port **or** `convertFileSrc` strategy.
- Thumbnail generation (`ffmpeg`) port.
- Commands for `SaveFileDialog` / `WriteFile` / `SelectDirectory`.
- Adapter switches these invokes from Wails → Tauri when feature-flagged.

### Features affected

Gallery browse, favorites via settings, rename/delete, editor export,
directory pickers, async `thumbnail-ready`.

### Dependencies

ffmpeg on PATH; dialog plugin optional; fs via Rust commands.

### Required tests

- Port `app_test.go` list/rename cases.
- Port thumbnail unit tests.
- Frontend Studio/Record tests with mocked commands.
- Manual: open large PNG/MP4 via served URL.

### Acceptance criteria

- Galleries list the same files as Wails from the same directories.
- Birth-time sorting works when `statx` available; mtime fallback otherwise.
- Editor can save PNG via dialog + write.
- `thumbnail-ready` updates UI.

### Rollback

Point adapter back to Wails bindings; leave Rust commands unused.

---

## Phase 4 — Screenshot capture (portal + overlay)

**Goal:** Full-screen and palette area capture parity.

### Files affected

- Rust `glowsnap_screenshot` (portal Screenshot + crop + naming).
- Orchestration: delay, hide panel, post-process clipboard/`xdg-open`/
  notification.
- Adapter: `TakeScreenshot`, area capture trio.

### Features affected

Palette screenshot buttons, overlay crop, post-capture options.

### Dependencies

Session D-Bus; xdg-desktop-portal + DE backend; clipboard CLIs; zbus.

### Required tests

- Unit: filename builder, crop (port Go tests).
- Mocked D-Bus response parsing if practical.
- **Manual gate** from `capture-architecture.md` screenshot columns.

### Acceptance criteria

- Full capture saves under configured dir with pattern.
- Overlay crop matches selected region on tested DEs.
- Cancel deletes temp; complete runs post-process flags.
- Parent window handle strategy documented (empty vs real handle) with test
  evidence.

### Rollback

Adapter routes capture commands to Wails/Go; Rust screenshot module disabled.
**Do not delete Go screenshot service until gate passes.**

---

## Phase 5 — Screencast capture (portal + PipeWire + GStreamer + audio)

**Goal:** Recording parity including pause/resume, mute toggles, events.

### Files affected

- Rust screencast modules (session, recorder, audio, paths, thumbnail hooks).
- Commands + events `recording-started` / `recording-ended`.
- Packaging notes for GStreamer plugins / PipeWire.

### Features affected

Recording settings, recording bar, mic/system toggles, output MP4, notifications
on end.

### Dependencies

`gst-launch-1.0` + `pipewiresrc`/`openh264enc`/`avenc_aac`/…, `pactl`, portal
ScreenCast, PipeWire.

### Required tests

- Port pipeline-arg and audio parsing tests.
- Manual gate: all recording columns in environment matrix.
- Stress: cancel, stop-while-paused, second start rejected.

### Acceptance criteria

- User can record monitor and window (portal picker).
- Mic and system audio behave as today (including live mute).
- Pause/resume via signals works; stop yields playable MP4.
- Only one recording at a time; cleanup on exit.

### Rollback

Keep Go screencast; adapter routes recording APIs to Wails.
**Do not delete Go screencast until gate passes.**

---

## Phase 6 — Cutover, packaging, CI, remove Wails

**Goal:** Tauri becomes the supported desktop shell; Wails removed carefully.

### Files affected

- `main.go`, `app.go`, `go.mod`, `wails.json`, `third_party/wails` (removal).
- `scripts/*`, `Dockerfile`, `.github/workflows/*`, Flatpak manifest.
- `AGENTS.md` / developer docs updates.
- Frontend: remove Wails dependency path entirely from adapter.

### Features affected

Build/dev/release workflow; packaging.

### Dependencies

Tauri build toolchain in CI images; Flatpak SDK adjustments (Node + Rust
instead of Go Wails).

### Required tests

- `./test.sh` (updated) green in CI.
- Release smoke: AppImage/Flatpak install on clean VM.
- Full capture matrix re-run on release candidates.

### Acceptance criteria

- No Wails runtime in production artifacts.
- Docs and scripts describe Tauri-only workflow.
- Version/about still works.

### Rollback

Revert cutover commit(s); re-release from last Wails tag. Keep Rust capture
code in tree only if it does not block Go builds (or maintain release branch).

---

## Phase 7 — Optional polish (explicitly deferred)

| Item | Status today | Note |
| ---- | ------------ | ---- |
| OS global shortcuts | Not implemented in Go | Only if product asks |
| Replace loopback HTTP with asset URLs | HTTP works | Optimize later |
| Implement `OpenToolsPalette` / `--palette` | Incomplete | Decide product intent |
| Wire `toggle-palette` emitter | Listener only | Ties to global shortcuts |
| Drop unused `TakeAreaScreenshot` | Bound but unused | Deprecate consciously |

---

## Dual-stack strategy (recommended)

Until Phase 6:

```text
Branch: refactor/switch-to-rust (or successor)
  ├── Wails/Go binary still buildable (source of truth for users)
  └── Tauri/Rust binary experimental
Frontend adapter selects backend via build flag / env:
  VITE_DESKTOP_BACKEND=wails|tauri
```

This allows Phase 4–5 validation without blocking Wails releases.

---

## Biggest risks (track across phases)

| Risk | Phase | Mitigation |
| ---- | ----- | ---------- |
| Portal parent window empty on Wayland | 4–5 | Obtain Tauri window handle; test per DE |
| GStreamer plugin / PipeWire in sandbox | 5–6 | Document deps; Flatpak finish-args |
| Frameless transparent window regressions | 2 | Early shell spike on Wayland+X11 |
| IPC large PNG byte arrays | 3 | Write via temp file or chunked write if needed |
| Settings merge semantics drift | 1 | Port tests + real user fixtures |
| Premature deletion of Go capture | 4–5 | Hard gate checklist |
| Frontend rewritten “while we’re here” | all | Reject scope; adapter-only UI edits |

---

## Approval checkpoint

**Stop here for approval before:**

- Initializing a Tauri project
- Adding Rust dependencies / crates
- Converting Go or TypeScript business logic
- Changing `package.json` / `go.mod` / lockfiles
- Deleting or replacing capture implementations

Requested decision from maintainers:

1. Approve Phase 0 (adapter seam) to start?
2. Confirm dual-stack (`VITE_DESKTOP_BACKEND`) vs immediate Tauri-only branch?
3. Confirm capture gate DEs (GNOME/KDE/wlroots/X11/Flatpak) as mandatory?
