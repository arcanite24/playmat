import { useEffect, useRef } from 'react';
import type { GameSessionState } from '../../core/game/gameSession';
import { formatActionKeyboard, matchesActionKey, matchesActionMouse, type BindActionId } from '../../core/input/keybinds';
import { BIND_ACTION_EVENT, getKeybinds, suppressMouseGesture } from '../stores/keybinds';
import { useSettings } from '../stores/settings';
import { notify } from '../stores/toasts';
import { ignoreMatchKey, matchKeysBlocked } from './keyboard';
import { cueSnapshot, pickCue, type CueSnapshot } from './cueRules';
import { playCue, warmAudio } from './sound';
import { beatsOf } from './beats';
import type { Cue } from './cueRules';

/**
 * Plays a cue when something worth hearing happens: your turn, a decision, spells, combat, damage and healing,
 * lands, draws, your clock running low, the result. M mutes and unmutes.
 */
export function useGameCues(state: GameSessionState, myId: string | null, autoPassing = false) {
  const previous = useRef<CueSnapshot | null>(null);
  // the audio is opened ahead of the first cue, so opening it never stalls an animation
  useEffect(() => warmAudio(), []);
  useEffect(() => {
    const now = cueSnapshot(state, myId);
    const cue = pickCue(previous.current, now, myId, autoPassing);
    previous.current = now;
    if (cue) playCue(cue, cueDelay(cue, state));
  }, [state, myId, autoPassing]);

  useEffect(() => {
    const toggleSound = () => {
      const { settings, update } = useSettings.getState();
      update({ sound: !settings.sound });
      const keyLabel = formatActionKeyboard(getKeybinds().mute);
      notify(settings.sound ? 'Sound off' : 'Sound on', keyLabel ? `Press ${keyLabel} to switch it back.` : '');
    };
    function onKey(event: KeyboardEvent) {
      if (ignoreMatchKey(event) || matchKeysBlocked()) return;
      if (!matchesActionKey(getKeybinds(), 'mute', event)) return;
      event.preventDefault();
      toggleSound();
    }
    function onMouseDown(event: MouseEvent) {
      if (event.defaultPrevented || matchKeysBlocked()) return;
      if (!matchesActionMouse(getKeybinds(), 'mute', event)) return;
      event.preventDefault();
      event.stopPropagation();
      suppressMouseGesture(event.button);
      toggleSound();
    }
    function onBindAction(event: Event) {
      if ((event as CustomEvent<BindActionId>).detail === 'mute') toggleSound();
    }
    window.addEventListener('keydown', onKey, true);
    window.addEventListener('mousedown', onMouseDown, true);
    window.addEventListener(BIND_ACTION_EVENT, onBindAction);
    return () => {
      window.removeEventListener('keydown', onKey, true);
      window.removeEventListener('mousedown', onMouseDown, true);
      window.removeEventListener(BIND_ACTION_EVENT, onBindAction);
    };
  }, []);
}

/**
 * When a cue plays: on the beat of what it belongs to in the effects drawn for the same view (beats.ts). Vfx sits
 * below the match stage, so its effect has noted the view's beats before this hook's effect runs. A hit sounds when
 * it lands, a card put down when its flight ends.
 */
function cueDelay(cue: Cue, state: GameSessionState): number {
  const beats = beatsOf(state.view);
  switch (cue) {
    case 'damage':
      return beats.impact;
    case 'land':
      return beats.land;
    case 'resolve':
      // a permanent spell resolves as it lands on the battlefield
      return beats.land || beats.impact;
    default:
      return 0;
  }
}
