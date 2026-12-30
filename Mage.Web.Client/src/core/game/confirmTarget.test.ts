import { describe, expect, test } from 'vitest';
import type { GameView } from '../../protocol/generated/views';
import { confirmsTarget, targetName, withPickedTarget } from './confirmTarget';
import { deriveInteraction } from './interaction';
import { parsePrompt } from './prompt';

const view = {
  myPlayerId: 'me', step: 'PRECOMBAT_MAIN', turn: 3,
  stack: { bolt: { id: 'bolt', name: 'Lightning Bolt' } },
  myHand: { land: { id: 'land', name: 'Forest' } },
  players: [
    { playerId: 'me', name: 'Alice', battlefield: { elf: { id: 'elf', name: 'Arbor Elf' } } },
    { playerId: 'them', name: 'Bob', battlefield: { walker: { id: 'walker', name: 'Nissa', cardTypes: ['PLANESWALKER'] } } },
  ],
} as unknown as GameView;

function asked(message: string, options: Record<string, unknown> = {}, on: GameView = view, targets = ['elf', 'them']) {
  return deriveInteraction(on, parsePrompt('GAME_TARGET', { message, flag: true, targets, options: { queryType: 'PICK_TARGET', ...options } }));
}

describe('confirming a target', () => {
  test('a target the server would lock in is confirmed', () => {
    expect(confirmsTarget(asked('Select any target (Inferno Titan)'), view, 'elf')).toBe(true);
    expect(confirmsTarget(asked('Select any target (Inferno Titan)'), view, 'them')).toBe(true);
  });

  test('what is no target, or can still be changed, is not', () => {
    expect(confirmsTarget(asked('Select any target'), view, 'walker')).toBe(false);
    // one already chosen is taken back
    expect(confirmsTarget(asked('Select any target', { chosenTargets: ['elf'] }), view, 'elf')).toBe(false);
    expect(confirmsTarget(asked('Select any target', { chosenTargets: ['elf'] }), view, 'them')).toBe(true);
    expect(confirmsTarget(asked('Select attacker to block'), view, 'elf')).toBe(false);
    expect(confirmsTarget(asked('Pick an ability', { queryType: 'PICK_ABILITY' }), view, 'elf')).toBe(false);
    // who starts, before the first turn
    expect(confirmsTarget(asked('Select a starting player'), { ...view, step: undefined }, 'them')).toBe(false);
    const combat = { ...view, step: 'DECLARE_ATTACKERS' } as GameView;
    expect(confirmsTarget(asked('Select player, planeswalker, or battle to attack', {}, combat, ['them', 'walker']), combat, 'them')).toBe(false);
    expect(confirmsTarget(deriveInteraction(view, parsePrompt('GAME_SELECT', { message: 'Play spells and abilities' })), view, 'elf')).toBe(false);
  });

  test('names what was picked', () => {
    expect(['them', 'elf', 'bolt', 'land', 'gone'].map((id) => targetName(view, id))).toEqual(['Bob', 'Arbor Elf', 'Lightning Bolt', 'Forest', null]);
  });

  test('shows the pick, and the main button sends it', () => {
    const second = asked('Select any target', { chosenTargets: ['elf'], 'UI.right.btn.text': 'Done' });
    expect(second.secondaryButtons.map((button) => button.label)).toContain('Undo selection');
    const picked = withPickedTarget(second, view, 'them');
    expect([...picked.selected]).toEqual(['elf', 'them']);
    expect(picked.headline).toBe('Target Bob?');
    expect(picked.mainButton).toMatchObject({ command: { type: 'uuid', id: 'them' }, shortcut: 'Space' });
    expect(picked.secondaryButtons.map((button) => button.label)).not.toContain('Undo selection');
  });
});
