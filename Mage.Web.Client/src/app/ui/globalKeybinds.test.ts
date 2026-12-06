// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { clearSuppressedMouseGesture, setKeybindCapturing, suppressMouseGesture, useKeybinds } from '../stores/keybinds';
import { useShellUi } from '../stores/shellUi';
import { startGlobalKeybinds } from './globalKeybinds';

describe('globalKeybinds', () => {
  let stop: (() => void) | null = null;

  beforeEach(() => {
    document.body.innerHTML = '';
    useKeybinds.getState().resetAll();
    useShellUi.setState({ settingsOpen: false, settingsTab: null });
    setKeybindCapturing(false);
    clearSuppressedMouseGesture();
    stop = startGlobalKeybinds();
  });

  afterEach(() => {
    stop?.();
    stop = null;
    setKeybindCapturing(false);
    clearSuppressedMouseGesture();
    useKeybinds.getState().resetAll();
    useShellUi.setState({ settingsOpen: false, settingsTab: null });
  });

  test('triggers openSettings on custom keyboard and mouse bindings while pausing during capture', () => {
    useKeybinds.getState().setBinding('openSettings', 'primary', { kind: 'key', code: 'F2', key: 'F2' });

    window.dispatchEvent(new KeyboardEvent('keydown', { code: 'F2', key: 'F2', cancelable: true }));
    expect(useShellUi.getState().settingsOpen).toBe(true);

    // Pauses while ControlsSettingsTab is capturing a new key
    setKeybindCapturing(true);
    window.dispatchEvent(new KeyboardEvent('keydown', { code: 'F2', key: 'F2', cancelable: true }));
    expect(useShellUi.getState().settingsOpen).toBe(true);
    setKeybindCapturing(false);

    // Mouse button binding toggles settings and suppresses follow-up auxclick
    useKeybinds.getState().setBinding('openSettings', 'primary', { kind: 'mouse', button: 3 });
    const auxClick = vi.fn();
    window.addEventListener('auxclick', auxClick);
    window.dispatchEvent(new MouseEvent('mousedown', { button: 3, cancelable: true }));
    const auxEvent = new MouseEvent('auxclick', { button: 3, cancelable: true });
    window.dispatchEvent(auxEvent);
    window.removeEventListener('auxclick', auxClick);

    expect(useShellUi.getState().settingsOpen).toBe(false);
    expect(auxEvent.defaultPrevented).toBe(true);
    expect(auxClick).not.toHaveBeenCalled();
  });

  test('custom navigation key moves focus and leaves default keys native', () => {
    document.body.innerHTML = '<button id="left">L</button><button id="right">R</button>';
    const left = document.getElementById('left')!;
    const right = document.getElementById('right')!;
    left.getClientRects = () => [{}] as unknown as DOMRectList;
    right.getClientRects = () => [{}] as unknown as DOMRectList;
    left.getBoundingClientRect = () => ({ left: 100, top: 100, right: 150, bottom: 150, width: 50, height: 50 }) as DOMRect;
    right.getBoundingClientRect = () => ({ left: 200, top: 100, right: 250, bottom: 150, width: 50, height: 50 }) as DOMRect;

    left.focus();
    // Default ArrowRight is left to native behavior (not intercepted globally)
    const nativeArrow = new KeyboardEvent('keydown', { code: 'ArrowRight', key: 'ArrowRight', cancelable: true });
    window.dispatchEvent(nativeArrow);
    expect(nativeArrow.defaultPrevented).toBe(false);

    // Custom KeyD triggers spatial navigation
    useKeybinds.getState().setBinding('navRight', 'primary', { kind: 'key', code: 'KeyD', key: 'd' });
    const customMove = new KeyboardEvent('keydown', { code: 'KeyD', key: 'd', cancelable: true });
    window.dispatchEvent(customMove);
    expect(customMove.defaultPrevented).toBe(true);
    expect(document.activeElement?.id).toBe('right');
  });

  test('suppressMouseGesture prevents follow-up click on modified left-click bindings', () => {
    document.body.innerHTML = '<button id="card">Card</button>';
    const card = document.getElementById('card')!;
    const onClick = vi.fn();
    card.addEventListener('click', onClick);

    suppressMouseGesture(0);
    const clickEvent = new MouseEvent('click', { button: 0, bubbles: true, cancelable: true });
    card.dispatchEvent(clickEvent);
    expect(clickEvent.defaultPrevented).toBe(true);
    expect(onClick).not.toHaveBeenCalled();
  });
});
