import {
  ACTION_META,
  isSameBind,
  matchesActionKey,
  matchesActionMouse,
  type BindActionId,
  type KeybindMap,
} from '../../core/input/keybinds';
import { getKeybinds, isKeybindCapturing, suppressMouseGesture } from '../stores/keybinds';
import { navigate, toggleSettings } from './gamepad';
import { isEditableEventTarget } from './keys';

type NavDirection = 'up' | 'down' | 'left' | 'right' | 'previous' | 'next';

const NAV_ACTIONS: readonly { id: BindActionId; dir: NavDirection }[] = [
  { id: 'navUp', dir: 'up' },
  { id: 'navDown', dir: 'down' },
  { id: 'navLeft', dir: 'left' },
  { id: 'navRight', dir: 'right' },
  { id: 'navPrev', dir: 'previous' },
  { id: 'navNext', dir: 'next' },
];

function isCustomKeyBinding(binds: KeybindMap, id: BindActionId): boolean {
  const current = binds[id].primary;
  if (!current || current.kind !== 'key') return false;
  return !isSameBind(current, ACTION_META[id].defaults.primary);
}

let started = false;

/**
 * Global keyboard and mouse listeners for app-wide bindings (`openSettings` and customized
 * navigation keys/mouse buttons). Loaded lazily after first paint so the entry chunk stays small.
 */
export function startGlobalKeybinds(): () => void {
  if (started || typeof window === 'undefined') return () => undefined;
  started = true;

  const onKeyDown = (event: KeyboardEvent) => {
    if (isKeybindCapturing() || event.defaultPrevented || event.repeat || event.isComposing || isEditableEventTarget(event.target)) return;
    const binds = getKeybinds();
    if (matchesActionKey(binds, 'openSettings', event)) {
      event.preventDefault();
      event.stopPropagation();
      toggleSettings();
      return;
    }
    for (const { id, dir } of NAV_ACTIONS) {
      // Leave browser-native Tab and arrow keys untouched unless the user rebound that navigation action.
      if (!isCustomKeyBinding(binds, id)) continue;
      if (matchesActionKey(binds, id, event)) {
        event.preventDefault();
        event.stopPropagation();
        navigate(dir);
        return;
      }
    }
  };

  const onMouseDown = (event: MouseEvent) => {
    if (isKeybindCapturing() || event.defaultPrevented || isEditableEventTarget(event.target)) return;
    const binds = getKeybinds();
    if (matchesActionMouse(binds, 'openSettings', event)) {
      event.preventDefault();
      event.stopPropagation();
      suppressMouseGesture(event.button);
      toggleSettings();
      return;
    }
    for (const { id, dir } of NAV_ACTIONS) {
      if (matchesActionMouse(binds, id, event)) {
        event.preventDefault();
        event.stopPropagation();
        suppressMouseGesture(event.button);
        navigate(dir);
        return;
      }
    }
  };

  window.addEventListener('keydown', onKeyDown, true);
  window.addEventListener('mousedown', onMouseDown, true);
  return () => {
    started = false;
    window.removeEventListener('keydown', onKeyDown, true);
    window.removeEventListener('mousedown', onMouseDown, true);
  };
}
