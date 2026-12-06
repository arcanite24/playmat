import { useEffect } from 'react';
import { matchesActionKey, matchesActionMouse, type BindActionId } from '../../core/input/keybinds';
import { BIND_ACTION_EVENT, getKeybinds, isKeybindCapturing, suppressMouseGesture } from '../stores/keybinds';
import { useT } from '../i18n';
import { useSettings } from '../stores/settings';
import { useToasts } from '../stores/toasts';
import type { MatchSize } from './matchLayout';

const SIZES: readonly MatchSize[] = ['fit', 'larger', 'largest'];

/** Browser zoom keys by default (Ctrl/Cmd with +, - or 0), customizable via keybinds. */
export function zoomStep(
  event: Pick<KeyboardEvent, 'key' | 'ctrlKey' | 'metaKey' | 'altKey'> & Partial<Pick<KeyboardEvent, 'code' | 'shiftKey'>>,
): 1 | -1 | 0 | null {
  const binds = getKeybinds();
  const normalized = { code: '', shiftKey: false, ...event };
  if (matchesActionKey(binds, 'zoomIn', normalized)) return 1;
  if (matchesActionKey(binds, 'zoomOut', normalized)) return -1;
  if (matchesActionKey(binds, 'zoomReset', normalized)) return 0;
  // '+' and '_' often arrive with Shift held when typing shifted '=' or '-'
  if (normalized.ctrlKey || normalized.metaKey) {
    if (!normalized.altKey && normalized.key === '+' && matchesActionKey(binds, 'zoomIn', { ...normalized, key: '=', shiftKey: false })) return 1;
    if (!normalized.altKey && normalized.key === '_' && matchesActionKey(binds, 'zoomOut', { ...normalized, key: '-', shiftKey: false })) return -1;
  }
  return null;
}

/** The match size a zoom step leads to: in or out one size, 0 back to fitting the window. */
export function nextMatchSize(size: MatchSize, step: 1 | -1 | 0): MatchSize {
  if (step === 0) return 'fit';
  const index = Math.max(0, SIZES.indexOf(size));
  return SIZES[Math.min(SIZES.length - 1, Math.max(0, index + step))];
}

/** How far a trackpad pinch (a ctrl wheel) has to go for one step. */
const PINCH_STEP = 60;

/**
 * The match fits the window, so the browser's own zoom cancels out (#147): during a match its keys and a trackpad
 * pinch step the Match size setting instead, and say so.
 */
export function useMatchZoomKeys(enabled: boolean) {
  const t = useT();
  useEffect(() => {
    if (!enabled) return;
    const apply = (step: 1 | -1 | 0) => {
      const { settings, update } = useSettings.getState();
      const next = nextMatchSize(settings.matchSize, step);
      if (next !== settings.matchSize) update({ matchSize: next });
      // one notice at a time, the latest size
      const title = t('settings.matchSize');
      useToasts.setState((state) => ({ toasts: state.toasts.filter((toast) => toast.title !== title) }));
      useToasts.getState().push({ title, message: t(next === 'fit' ? 'settings.matchSize.fit' : next === 'larger' ? 'settings.matchSize.larger' : 'settings.matchSize.largest'), tone: 'info' });
    };
    const onKey = (event: KeyboardEvent) => {
      if (isKeybindCapturing()) return;
      const step = zoomStep(event);
      if (step === null) return;
      event.preventDefault();
      apply(step);
    };
    const onMouseDown = (event: MouseEvent) => {
      if (isKeybindCapturing() || event.defaultPrevented) return;
      const binds = getKeybinds();
      const step = matchesActionMouse(binds, 'zoomIn', event)
        ? 1
        : matchesActionMouse(binds, 'zoomOut', event)
          ? -1
          : matchesActionMouse(binds, 'zoomReset', event)
            ? 0
            : null;
      if (step === null) return;
      event.preventDefault();
      event.stopPropagation();
      suppressMouseGesture(event.button);
      apply(step);
    };
    const onBindAction = (event: Event) => {
      const actionId = (event as CustomEvent<BindActionId>).detail;
      if (actionId === 'zoomIn') apply(1);
      else if (actionId === 'zoomOut') apply(-1);
      else if (actionId === 'zoomReset') apply(0);
    };
    let pinch = 0;
    const onWheel = (event: WheelEvent) => {
      if (!event.ctrlKey) return;
      event.preventDefault();
      pinch += event.deltaY;
      if (Math.abs(pinch) < PINCH_STEP) return;
      apply(pinch < 0 ? 1 : -1);
      pinch = 0;
    };
    window.addEventListener('keydown', onKey);
    window.addEventListener('mousedown', onMouseDown);
    window.addEventListener(BIND_ACTION_EVENT, onBindAction);
    window.addEventListener('wheel', onWheel, { passive: false });
    return () => {
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('mousedown', onMouseDown);
      window.removeEventListener(BIND_ACTION_EVENT, onBindAction);
      window.removeEventListener('wheel', onWheel);
    };
  }, [enabled, t]);
}
