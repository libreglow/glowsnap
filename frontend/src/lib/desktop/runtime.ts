/**
 * Desktop adapter — runtime helpers (events, window, logging).
 *
 * Phase 0: thin re-export of the Wails runtime APIs used by the UI.
 * Feature code must import from here instead of `wailsjs/runtime/runtime`.
 */
export {
  EventsOn,
  EventsEmit,
  EventsOff,
  EventsOnce,
  WindowFullscreen,
  WindowShow,
  WindowHide,
  WindowSetTitle,
  LogInfo,
  LogError,
} from "../../../wailsjs/runtime/runtime";
