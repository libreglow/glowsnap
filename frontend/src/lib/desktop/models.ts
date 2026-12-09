/**
 * Desktop adapter — shared DTO / model types from the backend bridge.
 *
 * Phase 0: re-export generated Wails models. Feature code and `src/types`
 * must import from here instead of `wailsjs/go/models`.
 */
export { main, screencast, settings } from "../../../wailsjs/go/models";
