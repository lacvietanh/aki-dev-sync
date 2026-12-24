import { ref } from "vue";
import {
  getCurrentWindow,
  LogicalPosition,
  LogicalSize,
  availableMonitors,
  primaryMonitor,
  currentMonitor,
} from "@tauri-apps/api/window";
// Boundary (ENV-1, docs/plan/done/remote-control.md §9): native window control is meaningless on a companion.
import { isHost } from "../services/bridge";

const PIN_STORAGE_KEY = "aki-devsync-pin-all-spaces";
const LEGACY_KEYS = [
  "aki-devsync-window-view",
  "aki-devsync-window-bounds",
  "aki-devsync-remember-view",
  "aki-devsync-window-bounds-pt",
];

const isPinned = ref(localStorage.getItem(PIN_STORAGE_KEY) === "true");

// Session-only menu-highlight state, not restored on next launch.
const savedView = ref({});

// Width presets (logical px). NARROW matches tauri.conf.json's minWidth (440) exactly.
const NARROW_WIDTH = 440;
const WIDE_WIDTH = 768;
const ULTRAWIDE_WIDTH = 1400;

/** Companion shape: every key the host returns (AppHeader destructures all — missing key crashes); the async ones must return a Promise (call sites use `.catch`). */
function companionWindow() {
  const noop = () => {};
  const noopAsync = () => Promise.resolve();
  return {
    startDragging: noop,
    minimize: noop,
    closeWin: noop,
    isPinned,
    togglePin: noop,
    restorePin: noop,
    applyView: noopAsync,
    applyViewCombo: noopAsync,
    toggleUltrawide: noopAsync,
    savedView,
    nativeWindow: false,
  };
}

export function useAppWindow() {
  // getCurrentWindow() throws on a companion (no __TAURI_INTERNALS__) and takes the app down — bail out first.
  if (!isHost) return companionWindow();

  LEGACY_KEYS.forEach((k) => localStorage.removeItem(k));

  const appWindow = getCurrentWindow();

  function minimize() {
    appWindow.minimize();
  }

  function closeWin() {
    appWindow.close();
  }

  function startDragging() {
    appWindow.startDragging();
  }

  function applyPinned(pinned) {
    appWindow.setAlwaysOnTop(pinned);
    appWindow.setVisibleOnAllWorkspaces(pinned);
  }

  function togglePin() {
    isPinned.value = !isPinned.value;
    localStorage.setItem(PIN_STORAGE_KEY, String(isPinned.value));
    applyPinned(isPinned.value);
  }

  function restorePin() {
    if (isPinned.value) applyPinned(true);
  }

  /** Sets width to widthLogical capped at the work area, keeps height; nudges x back on-screen only if the new width would push past the monitor edge. */
  async function setWidthPreset(widthLogical) {
    const [scaleFactor, outerSize, outerPos, monitor] = await Promise.all([
      appWindow.scaleFactor(),
      appWindow.outerSize(),
      appWindow.outerPosition(),
      currentMonitor(),
    ]);
    const heightLogical = outerSize.toLogical(scaleFactor).height;

    if (!monitor) {
      await appWindow.setSize(new LogicalSize(widthLogical, heightLogical));
      return;
    }
    const waPos = monitor.workArea.position.toLogical(monitor.scaleFactor);
    const waSize = monitor.workArea.size.toLogical(monitor.scaleFactor);
    // Cap before resizing: a preset wider than the display would otherwise hang off the right edge, and nudging x alone cannot bring it back.
    const targetWidth = Math.min(widthLogical, waSize.width);
    await appWindow.setSize(new LogicalSize(targetWidth, heightLogical));

    const outerPosLogical = outerPos.toLogical(scaleFactor);
    const minX = waPos.x;
    const maxX = waPos.x + waSize.width;
    let x = outerPosLogical.x;
    if (x + targetWidth > maxX) x = maxX - targetWidth;
    if (x < minX) x = minX;
    if (x !== outerPosLogical.x) {
      await appWindow.setPosition(new LogicalPosition(x, outerPosLogical.y));
    }
  }

  /** Menu presets grouped by independent axis (`width` resizes, `place` positions) — e.g. narrow must survive Center Primary. */
  const VIEWS = {
    width: {
      narrow: () => setWidthPreset(NARROW_WIDTH),
      wide: () => setWidthPreset(WIDE_WIDTH),
      ultrawide: () => setWidthPreset(ULTRAWIDE_WIDTH),
    },
    place: {
      stick: () => stickTopLeft(),
      center: () => centerPrimary(),
    },
  };

  /** A combo fires a full grid column (both axes) so one keystroke lands a complete layout. */
  const VIEW_COMBOS = {
    1: { width: "narrow", place: "stick" },
    2: { width: "wide", place: "center" },
  };

  async function applyView(axis, name) {
    savedView.value = { ...savedView.value, [axis]: name };
    await VIEWS[axis][name]();
  }

  /** Toggles the width axis between narrow and ultrawide, reading the last-applied preset from `savedView` rather than the window's real (possibly hand-dragged) width. */
  async function toggleUltrawide() {
    await applyView("width", savedView.value.width === "ultrawide" ? "narrow" : "ultrawide");
  }

  /** Width before placement: `setWidthPreset` may nudge x to keep the window on-screen, so running it after a placement would undo that placement. */
  async function applyViewCombo(slot) {
    const combo = VIEW_COMBOS[slot];
    if (!combo) return;
    await applyView("width", combo.width);
    await applyView("place", combo.place);
  }

  /** Moves the window flush against the current monitor's work area, spanning its full height; falls back to the topmost-leftmost monitor if the current one can't be determined. */
  async function stickTopLeft() {
    let target = await currentMonitor();
    if (!target) {
      const monitors = await availableMonitors();
      if (!monitors.length) return;
      target = monitors.reduce((best, m) =>
        m.position.x + m.position.y < best.position.x + best.position.y ? m : best
      );
    }

    const workPos = target.workArea.position.toLogical(target.scaleFactor);
    const workSize = target.workArea.size.toLogical(target.scaleFactor);
    await appWindow.setPosition(new LogicalPosition(workPos.x, workPos.y));

    const outerSize = await appWindow.outerSize();
    const widthLogical = outerSize.toLogical(await appWindow.scaleFactor()).width;
    await appWindow.setSize(new LogicalSize(widthLogical, workSize.height));
  }

  /** Centers the window on the primary monitor specifically. Repositions only, no resize. */
  async function centerPrimary() {
    const monitor = await primaryMonitor();
    if (!monitor) return;
    const monitorPos = monitor.position.toLogical(monitor.scaleFactor);
    const monitorSize = monitor.size.toLogical(monitor.scaleFactor);
    const outerSize = (await appWindow.outerSize()).toLogical(await appWindow.scaleFactor());
    const x = monitorPos.x + (monitorSize.width - outerSize.width) / 2;
    const y = monitorPos.y + (monitorSize.height - outerSize.height) / 2;
    await appWindow.setPosition(new LogicalPosition(x, y));
  }

  return {
    minimize,
    closeWin,
    startDragging,
    isPinned,
    togglePin,
    restorePin,
    applyView,
    applyViewCombo,
    toggleUltrawide,
    savedView,
    nativeWindow: true,
  };
}
