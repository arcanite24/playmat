// @vitest-environment happy-dom
import { cleanup, fireEvent, render } from '@testing-library/react';
import { afterEach, describe, expect, test, vi } from 'vitest';
import type { CommanderStatus } from '../../core/game/commander';
import type { PlayerView } from '../../protocol/generated/views';
import { useMatchUi } from './matchUi';
import { MiniPiles, Piles } from './Piles';

const player: PlayerView = {
  playerId: 'p2',
  name: 'Kismet',
  libraryCount: 84,
  graveyard: {},
  exile: {},
  commandList: [],
};

function commander(zone: CommanderStatus['zone'], tax = 0): CommanderStatus {
  return {
    id: 'cmd-1',
    name: "Atraxa, Praetors' Voice",
    ownerId: 'p2',
    zone,
    casts: tax / 2,
    tax,
    damage: [],
    card: { id: 'cmd-1', name: "Atraxa, Praetors' Voice" },
  };
}

describe('Piles', () => {
  const momirPlayer: PlayerView = { ...player, commandList: [{ id: 'momir', name: 'Emblem Momir' }] };

  afterEach(() => {
    cleanup();
    useMatchUi.getState().openViewer(null);
  });

  test('activates an emblem the server lists as playable', () => {
    const onCast = vi.fn();
    const { getByRole } = render(<Piles player={momirPlayer} sleeve="" isMe clickable={new Set(['momir'])} onCast={onCast} />);
    fireEvent.click(getByRole('button', { name: /Activate Emblem Momir/ }));
    expect(onCast).toHaveBeenCalledWith('momir');
  });

  test('opens the command zone when the emblem cannot be activated', () => {
    const onCast = vi.fn();
    const { getByRole } = render(<Piles player={momirPlayer} sleeve="" isMe clickable={new Set()} onCast={onCast} />);
    fireEvent.click(getByRole('button', { name: /Your command zone/ }));
    expect(onCast).not.toHaveBeenCalled();
    expect(useMatchUi.getState().viewer?.title).toBe('Your command zone');
  });

  test('keeps the emblem button focused when it stops being activatable', () => {
    const { getByRole, rerender } = render(<Piles player={momirPlayer} sleeve="" isMe clickable={new Set(['momir'])} onCast={vi.fn()} />);
    const button = getByRole('button', { name: /Activate Emblem Momir/ });
    button.focus();
    rerender(<Piles player={momirPlayer} sleeve="" isMe clickable={new Set()} onCast={vi.fn()} />);
    expect(document.activeElement).toBe(button);
    expect(button.getAttribute('aria-label')).not.toMatch(/Activate/);
  });

  test('shares one pile between several emblems that cannot be activated', () => {
    const twoEmblems: PlayerView = { ...player, commandList: [{ id: 'a', name: 'Emblem A' }, { id: 'b', name: 'Emblem B' }] };
    const { getByRole } = render(<Piles player={twoEmblems} sleeve="" isMe clickable={new Set()} onCast={vi.fn()} />);
    expect(getByRole('button', { name: /Your command zone, 2 cards/ })).toBeTruthy();
  });
});

describe('MiniPiles', () => {
  test('keeps enemy commander chips visible when the commander enters the battlefield, graveyard or exile', () => {
    const { getByRole, rerender } = render(<MiniPiles player={player} commanders={[commander('command', 2)]} />);
    const inCommand = getByRole('button', { name: /Atraxa, Praetors' Voice is in the command zone, costs 2 more/i });
    expect(inCommand.textContent).toContain('Atraxa');
    expect(inCommand.textContent).toContain('+2');

    rerender(<MiniPiles player={player} commanders={[commander('battlefield', 2)]} />);
    const onBoard = getByRole('button', { name: /Atraxa, Praetors' Voice is on the battlefield/i });
    expect(onBoard.textContent).toContain('Atraxa');
    expect(onBoard.textContent).not.toContain('+2');

    rerender(<MiniPiles player={player} commanders={[commander('graveyard', 2)]} />);
    expect(getByRole('button', { name: /Atraxa, Praetors' Voice is in the graveyard/i })).toBeTruthy();

    rerender(<MiniPiles player={player} commanders={[commander('exile', 2)]} />);
    expect(getByRole('button', { name: /Atraxa, Praetors' Voice is in exile/i })).toBeTruthy();
  });
});
