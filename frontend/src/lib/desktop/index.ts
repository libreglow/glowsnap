/**
 * Desktop integration layer for GlowSnap.
 *
 * Prefer importing from `./app`, `./runtime`, or `./models` so Vitest can
 * mock commands and runtime independently. This barrel re-exports everything
 * for convenience and documentation.
 */
export * from "./app";
export * from "./runtime";
export { main, screencast, settings } from "./models";
