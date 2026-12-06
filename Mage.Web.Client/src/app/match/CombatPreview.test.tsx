// @vitest-environment happy-dom
import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, test } from 'vitest';
import type { GameView } from '../../protocol/generated/views';
import { CombatPreview } from './CombatPreview';

function view(): GameView {
  return {
    myPlayerId: 'me',
    players: [
      { playerId: 'me', name: 'Me', life: 20 },
      { playerId: 'them', name: 'Opponent', life: 20 },
    ],
    combat: [
      {
        defenderId: 'me',
        attackers: { a1: { id: 'a1', name: 'Grizzly Bears', power: '2', toughness: '2', controllerId: 'them' } },
        blockers: {},
      },
    ],
  } as unknown as GameView;
}

describe('CombatPreview', () => {
  test('can be collapsed and expanded while declaring blockers', () => {
    render(<CombatPreview view={view()} mode="declareBlockers" />);
    expect(screen.getByText(/Grizzly Bears 2\/2 unblocked/)).toBeTruthy();
    const toggle = screen.getByRole('button', { name: 'Collapse combat estimate' });
    fireEvent.click(toggle);
    expect(screen.queryByText(/Grizzly Bears 2\/2 unblocked/)).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Expand combat estimate' }));
    expect(screen.getByText(/Grizzly Bears 2\/2 unblocked/)).toBeTruthy();
  });
});
