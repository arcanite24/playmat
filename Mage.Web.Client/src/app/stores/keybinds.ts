import { create } from 'zustand';
import {
  ACTION_META,
  assignGamepadBind,
  assignPointerOrKeyBind,
  defaultKeybinds,
  normalizeKeybinds,
  type BindActionId,
  type GamepadButtonIndex,
  type KeybindMap,
  type PointerOrKeyBind,
} from '../../core/input/keybinds';
import { readJson, writeJson } from './persist';

const KEYBINDS_KEY = 'playmat.keybinds';

interface KeybindsState {
  binds: KeybindMap;
  setBinding(actionId: BindActionId, slot: 'primary' | 'secondary', value: PointerOrKeyBind | null): BindActionId | null;
  setGamepadBinding(actionId: BindActionId, button: GamepadButtonIndex | null): BindActionId | null;
  resetAction(actionId: BindActionId): void;
  resetAll(): void;
}

export const useKeybinds = create<KeybindsState>((set, get) => ({
  binds: normalizeKeybinds(readJson<Partial<Record<BindActionId, Partial<KeybindMap[BindActionId]>>> | null>(KEYBINDS_KEY, null)),

  setBinding(actionId, slot, value) {
    const { next, displaced } = assignPointerOrKeyBind(get().binds, actionId, slot, value);
    writeJson(KEYBINDS_KEY, next);
    set({ binds: next });
    return displaced;
  },

  setGamepadBinding(actionId, button) {
    const { next, displaced } = assignGamepadBind(get().binds, actionId, button);
    writeJson(KEYBINDS_KEY, next);
    set({ binds: next });
    return displaced;
  },

  resetAction(actionId) {
    const defaults = defaultKeybinds();
    const cur = get().binds;
    let next = cur;
    next = assignPointerOrKeyBind(next, actionId, 'primary', defaults[actionId].primary).next;
    if (ACTION_META[actionId].hasSecondary) {
      next = assignPointerOrKeyBind(next, actionId, 'secondary', defaults[actionId].secondary ?? null).next;
    }
    next = assignGamepadBind(next, actionId, defaults[actionId].gamepad).next;
    writeJson(KEYBINDS_KEY, next);
    set({ binds: next });
  },

  resetAll() {
    const next = defaultKeybinds();
    writeJson(KEYBINDS_KEY, next);
    set({ binds: next });
  },
}));

export const getKeybinds = (): KeybindMap => useKeybinds.getState().binds;

/** Window event used when a controller/mouse action triggers without a matching keyboard chord. */
export const BIND_ACTION_EVENT = 'playmat:bind-action';

export function dispatchBindAction(actionId: BindActionId): void {
  window.dispatchEvent(new CustomEvent<BindActionId>(BIND_ACTION_EVENT, { detail: actionId }));
}

/**
 * Suppresses native browser follow-up events (`click`, `auxclick`, `contextmenu`) for a mouse
 * gesture already consumed on `mousedown` by a custom mouse binding.
 */
let suppressedMouse: { button: number; expires: number } | null = null;
let mouseSuppressInstalled = false;

function ensureMouseSuppressListeners(): void {
  if (mouseSuppressInstalled || typeof window === 'undefined') return;
  mouseSuppressInstalled = true;
  const clearExpired = () => {
    if (suppressedMouse && Date.now() > suppressedMouse.expires) suppressedMouse = null;
  };
  const swallow = (event: MouseEvent) => {
    clearExpired();
    if (!suppressedMouse || event.button !== suppressedMouse.button) return;
    event.preventDefault();
    event.stopPropagation();
    if (event.type === 'click') suppressedMouse = null;
  };
  const onUp = (event: MouseEvent) => {
    clearExpired();
    if (!suppressedMouse || event.button !== suppressedMouse.button) return;
    // Keep suppression active briefly so both auxclick and contextmenu (whose ordering differs by OS) are caught.
    const current = suppressedMouse;
    setTimeout(() => {
      if (suppressedMouse === current) suppressedMouse = null;
    }, 50);
  };
  window.addEventListener('click', swallow, true);
  window.addEventListener('auxclick', swallow, true);
  window.addEventListener('contextmenu', swallow, true);
  window.addEventListener('mouseup', onUp, true);
}

export function suppressMouseGesture(button: number): void {
  ensureMouseSuppressListeners();
  suppressedMouse = { button, expires: Date.now() + 500 };
}

export function clearSuppressedMouseGesture(): void {
  suppressedMouse = null;
}

let capturingKeybind = false;

export function setKeybindCapturing(active: boolean): void {
  capturingKeybind = active;
}

export function isKeybindCapturing(): boolean {
  return capturingKeybind;
}
