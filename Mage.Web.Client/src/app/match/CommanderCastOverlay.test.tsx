import { render, screen } from '@testing-library/react';
import { describe, expect, test } from 'vitest';
import { commanderPalette } from './commanderCast';
import { CommanderCastStage } from './CommanderCastOverlay';

describe('CommanderCastStage', () => {
  test('renders first cast banner, card name, summoner, and P/T chip', () => {
    render(
      <CommanderCastStage
        event={{
          key: 'k1',
          id: 's1',
          cardId: 'c1',
          name: 'Krenko, Mob Boss',
          card: { id: 'c1', name: 'Krenko, Mob Boss', power: '3', toughness: '3', color: { red: true } },
          ownerId: 'p1',
          casterName: 'Alice',
          isMe: true,
          casts: 1,
          tax: 0,
          palette: commanderPalette({ color: { red: true } }),
        }}
      />,
    );

    expect(screen.getByTestId('commander-cast-overlay')).toBeTruthy();
    expect(screen.getByText('Commander cast')).toBeTruthy();
    expect(screen.getByRole('heading', { hidden: true, name: 'Krenko, Mob Boss' })).toBeTruthy();
    expect(screen.getByText('You summon')).toBeTruthy();
    expect(screen.getAllByText('3/3').length).toBeGreaterThanOrEqual(1);
  });

  test('shows cast count and commander tax on subsequent casts', () => {
    render(
      <CommanderCastStage
        event={{
          key: 'k2',
          id: 's2',
          cardId: 'c2',
          name: 'Meren of Clan Nel Toth',
          card: { id: 'c2', name: 'Meren of Clan Nel Toth', power: '3', toughness: '4', color: { black: true, green: true } },
          ownerId: 'p2',
          casterName: 'Bob',
          isMe: false,
          casts: 3,
          tax: 4,
          palette: commanderPalette({ color: { black: true, green: true } }),
        }}
      />,
    );

    expect(screen.getByText('Commander returns · Cast #3 (+4 tax)')).toBeTruthy();
    expect(screen.getByText('Bob summons')).toBeTruthy();
  });
});
