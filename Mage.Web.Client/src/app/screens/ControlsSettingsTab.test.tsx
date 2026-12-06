// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, test } from 'vitest';
import { registerMessages } from '../i18n';
import settingsMessages from '../i18n/en/settings';
import { useKeybinds } from '../stores/keybinds';
import { ControlsSettingsTab } from './ControlsSettingsTab';

registerMessages(settingsMessages);

describe('ControlsSettingsTab', () => {
  beforeEach(() => {
    localStorage.clear();
    useKeybinds.getState().resetAll();
  });

  afterEach(() => {
    cleanup();
    useKeybinds.getState().resetAll();
  });

  test('captures keyboard and mouse bindings and reports displaced conflicts', () => {
    render(<ControlsSettingsTab />);

    const passTurnSlot = screen.getByRole('button', { name: /Pass turn: Primary key or mouse button/i });
    fireEvent.click(passTurnSlot);
    expect(passTurnSlot.textContent).toContain('Press key or click');

    // Bind Pass turn to M (displacing Mute audio)
    fireEvent.keyDown(window, { code: 'KeyM', key: 'm' });
    expect(screen.getByRole('status').textContent).toContain('Mute / unmute audio');
    expect(useKeybinds.getState().binds.mute.primary).toBeNull();

    // Capture a mouse side button (Mouse 4) for Undo
    const undoSlot = screen.getByRole('button', { name: /Undo: Primary key or mouse button/i });
    fireEvent.click(undoSlot);
    fireEvent.mouseDown(window, { button: 3 });
    expect(useKeybinds.getState().binds.undo.primary).toEqual({ kind: 'mouse', button: 3 });

    // Bare left click does not overwrite a binding
    const muteSlot = screen.getByRole('button', { name: /Mute \/ unmute audio: Primary key or mouse button/i });
    fireEvent.click(muteSlot);
    fireEvent.mouseDown(window, { button: 0 });
    expect(useKeybinds.getState().binds.mute.primary).toBeNull();
  });

  test('assigns controller buttons via selector and resets defaults', () => {
    render(<ControlsSettingsTab />);

    const undoPadSelect = screen.getByRole('combobox', { name: /Undo: Choose controller button/i });
    fireEvent.change(undoPadSelect, { target: { value: '6' } });
    expect(useKeybinds.getState().binds.undo.gamepad).toBe(6);

    fireEvent.click(screen.getByRole('button', { name: /Reset all controls/i }));
    expect(useKeybinds.getState().binds.undo.gamepad).toBeNull();
  });

  test('clicking an active capture slot cancels cleanly and supports modifier-only chord capture', () => {
    render(<ControlsSettingsTab />);

    const fcSlot = screen.getByRole('button', { name: /Full control: Primary key or mouse button/i });
    fireEvent.click(fcSlot);
    expect(fcSlot.textContent).toContain('Press key or click');

    // Clicking the same active capture slot cancels instead of immediately re-entering capture
    fireEvent.mouseDown(fcSlot, { button: 0 });
    fireEvent.click(fcSlot);
    expect(fcSlot.textContent).toBe('Ctrl+Shift');

    // Re-open capture and record Alt+Shift modifier-only chord on keyup
    fireEvent.click(fcSlot);
    fireEvent.keyDown(window, { key: 'Alt', altKey: true });
    fireEvent.keyDown(window, { key: 'Shift', altKey: true, shiftKey: true });
    fireEvent.keyUp(window, { key: 'Shift', altKey: true, shiftKey: false });
    expect(useKeybinds.getState().binds.fullControl.primary).toEqual({
      kind: 'modifiers',
      alt: true,
      shift: true,
    });
  });
});
