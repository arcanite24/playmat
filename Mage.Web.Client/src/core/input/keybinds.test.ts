// @vitest-environment happy-dom
import { beforeEach, describe, expect, test } from 'vitest';
import {
  ariaKeyShortcuts,
  assignGamepadBind,
  assignPointerOrKeyBind,
  bindFromKeyboardEvent,
  bindFromMouseEvent,
  defaultKeybinds,
  formatActionKeyboard,
  formatBind,
  formatGamepadButton,
  matchesActionKey,
  matchesActionMouse,
  normalizeKeybinds,
} from './keybinds';
import { useKeybinds } from '../../app/stores/keybinds';

describe('keybinds core', () => {
  test('provides expected defaults matching existing controls', () => {
    const binds = defaultKeybinds();
    expect(formatActionKeyboard(binds.primary)).toBe('Space / Enter');
    expect(formatActionKeyboard(binds.passTurn)).toBe('Shift+Enter');
    expect(formatActionKeyboard(binds.fullControl)).toBe('Ctrl+Shift');
    expect(formatBind(binds.inspect.primary)).toBe('Right Click');
    expect(formatGamepadButton(binds.primary.gamepad)).toBe('A');
    expect(formatGamepadButton(binds.inspect.gamepad)).toBe('RT');
    expect(ariaKeyShortcuts(binds.primary)).toBe('Space Enter');
  });

  test('normalizes partial saved state by keeping defaults for new actions', () => {
    const normalized = normalizeKeybinds({
      passTurn: { primary: { kind: 'key', code: 'KeyP', key: 'p' }, gamepad: 6 },
    });
    expect(formatBind(normalized.passTurn.primary)).toBe('P');
    expect(normalized.passTurn.gamepad).toBe(6);
    expect(formatBind(normalized.undo.primary)).toBe('Ctrl+Z');
  });

  test('matches keyboard and mouse bindings accurately including partial test events', () => {
    const binds = defaultKeybinds();
    expect(matchesActionKey(binds, 'undo', { code: 'KeyZ', key: 'z', ctrlKey: true, altKey: false, shiftKey: false, metaKey: false })).toBe(true);
    expect(matchesActionKey(binds, 'undo', { code: 'KeyZ', key: 'z', ctrlKey: false, altKey: false, shiftKey: false, metaKey: true })).toBe(true);
    expect(matchesActionKey(binds, 'zoomIn', { code: '', key: '=', ctrlKey: true, altKey: false, metaKey: false, shiftKey: false })).toBe(true);
    expect(matchesActionMouse(binds, 'inspect', { button: 2, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false })).toBe(true);
    expect(matchesActionMouse(binds, 'inspect', { button: 2, ctrlKey: false, altKey: false, shiftKey: true, metaKey: false })).toBe(false);
  });

  test('captures keyboard and mouse inputs while protecting bare left click', () => {
    expect(bindFromKeyboardEvent({ code: 'ShiftLeft', key: 'Shift', ctrlKey: false, altKey: false, shiftKey: true, metaKey: false })).toBeNull();
    expect(bindFromKeyboardEvent({ code: 'KeyK', key: 'k', ctrlKey: true, altKey: false, shiftKey: false, metaKey: false })).toEqual({
      kind: 'key',
      code: 'KeyK',
      key: 'k',
      mod: true,
    });

    expect(bindFromMouseEvent({ button: 0, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false })).toBeNull();
    expect(bindFromMouseEvent({ button: 0, ctrlKey: false, altKey: false, shiftKey: true, metaKey: false })).toEqual({
      kind: 'mouse',
      button: 0,
      shift: true,
    });
    expect(bindFromMouseEvent({ button: 3, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false })).toEqual({
      kind: 'mouse',
      button: 3,
    });
  });

  test('displaces duplicate pointer/key and gamepad bindings across actions', () => {
    const binds = defaultKeybinds();
    const keyResult = assignPointerOrKeyBind(binds, 'passTurn', 'primary', { kind: 'key', code: 'KeyM', key: 'm' });
    expect(keyResult.displaced).toBe('mute');
    expect(keyResult.next.mute.primary).toBeNull();
    expect(formatBind(keyResult.next.passTurn.primary)).toBe('M');

    const padResult = assignGamepadBind(binds, 'undo', 3); // Y was passTurn
    expect(padResult.displaced).toBe('passTurn');
    expect(padResult.next.passTurn.gamepad).toBeNull();
    expect(padResult.next.undo.gamepad).toBe(3);
  });

  test('handles undefined or missing key/code fields safely (autofill/synthetic events)', () => {
    const binds = defaultKeybinds();
    const malformedEvent = { code: undefined, key: undefined, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false } as unknown as KeyboardEvent;
    expect(matchesActionKey(binds, 'primary', malformedEvent)).toBe(false);
    expect(matchesActionKey(binds, 'undo', malformedEvent)).toBe(false);
    expect(bindFromKeyboardEvent(malformedEvent)).toBeNull();

    const malformedBind = { kind: 'key', code: undefined, key: undefined } as unknown as NonNullable<Parameters<typeof formatBind>[0]>;
    expect(formatBind(malformedBind)).toBe('');
    expect(ariaKeyShortcuts({ primary: malformedBind, gamepad: null })).toBeUndefined();
    const custom = normalizeKeybinds({ mute: { primary: malformedBind } });
    expect(matchesActionKey(custom, 'mute', { code: 'KeyM', key: 'm', ctrlKey: false, altKey: false, shiftKey: false, metaKey: false })).toBe(false);
  });
});

describe('useKeybinds store', () => {
  beforeEach(() => {
    localStorage.clear();
    useKeybinds.getState().resetAll();
  });

  test('persists rebindings and resets single or all actions', () => {
    const displaced = useKeybinds.getState().setBinding('passTurn', 'primary', { kind: 'mouse', button: 3 });
    expect(displaced).toBeNull();
    expect(useKeybinds.getState().binds.passTurn.primary).toEqual({ kind: 'mouse', button: 3 });

    useKeybinds.getState().setGamepadBinding('mute', 8);
    expect(useKeybinds.getState().binds.mute.gamepad).toBe(8);

    useKeybinds.getState().resetAction('passTurn');
    expect(formatBind(useKeybinds.getState().binds.passTurn.primary)).toBe('Shift+Enter');
    expect(useKeybinds.getState().binds.mute.gamepad).toBe(8);

    useKeybinds.getState().resetAll();
    expect(useKeybinds.getState().binds.mute.gamepad).toBeNull();
  });
});
