import { fireEvent, render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, test, vi } from 'vitest';
import { api } from '../connection';
import { registerMessages } from '../i18n';
import career from '../i18n/en/career';
import { useGames } from '../stores/games';
import { ActiveRankedControls, Recent, ResultCard } from './CareerRankedScreen';
import { resumeRankedGame } from './rankedData';

registerMessages(career);

describe('ResultCard', () => {
  test('a League game says the packs and wildcards it paid', () => {
    render(<ResultCard result={{ tableId: 't', status: 'won', stepBefore: 3, stepAfter: 4, labelBefore: 'Bronze 4', labelAfter: 'Bronze 3', queue: 'league', packs: 1, wildcards: { rare: 1 }, reached: [], cosmetics: [] }} />);
    expect(screen.getByText(/1 League pack · 1 wildcard \(Rare\)/)).toBeTruthy();
  });

  test('an Open game shows no League line', () => {
    render(<ResultCard result={{ tableId: 't', status: 'lost', stepBefore: 0, stepAfter: 0, reached: [], cosmetics: [], tokens: 0 }} />);
    expect(screen.queryByText(/League pack/)).toBeNull();
  });

  test('hides AI deck name by default on ResultCard and Recent', () => {
    const onInspect = vi.fn();
    render(
      <>
        <ResultCard
          result={{
            tableId: 't-1',
            status: 'won',
            stepBefore: 0,
            stepAfter: 1,
            labelBefore: 'Bronze 4',
            labelAfter: 'Bronze 4',
            opponent: { botId: 'bot-1', name: 'Brann Blackwood', deckName: 'Banner Humans' },
            reached: [],
            cosmetics: [],
          }}
          onInspect={onInspect}
        />
        <Recent
          state={{
            recent: [{
              id: 't-1',
              status: 'won',
              deck: 'Selesnya Company',
              turns: 6,
              botArchetype: 'tribal',
              inspectable: true,
              opponent: { botId: 'bot-1', name: 'Brann Blackwood', deckName: 'Banner Humans' },
            }],
          }}
          onInspect={onInspect}
        />
      </>,
    );
    expect(screen.getAllByText(/Brann Blackwood/).length).toBeGreaterThanOrEqual(2);
    expect(screen.queryByText(/Banner Humans/)).toBeNull();
    expect(screen.getAllByRole('button', { name: 'Inspect deck' }).length).toBe(2);
  });

  test('in-progress ranked game exposes Continue and Concede controls (#617)', () => {
    const onContinue = vi.fn();
    render(
      <MemoryRouter>
        <ActiveRankedControls
          state={{ playing: true, playingTableId: 't-live', playingGameId: 'g-live' }}
          returnPath="/career/ranked?format=standard"
        />
        <Recent
          state={{
            playing: true,
            playingTableId: 't-live',
            playingGameId: 'g-live',
            recent: [{
              id: 't-live',
              status: 'playing',
              deck: 'Mono-Red Aggro',
              opponent: { botId: 'bot-1', name: 'Kira Vance' },
            }],
          }}
          onContinue={onContinue}
        />
      </MemoryRouter>,
    );
    expect(screen.getByRole('button', { name: 'Continue game' })).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Continue' }));
    expect(onContinue).toHaveBeenCalledTimes(1);

    // Concede asks for confirmation first so players do not forfeit by accident
    fireEvent.click(screen.getByRole('button', { name: 'Concede' }));
    expect(screen.getByRole('button', { name: 'Confirm concede' })).toBeTruthy();
    expect(screen.getByText('Conceding ends the match as a loss.')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(screen.queryByRole('button', { name: 'Confirm concede' })).toBeNull();
  });

  test('resumeRankedGame clears a stale gameOver session and rejoins (#653)', async () => {
    const gameId = 'g-stale-653';
    const joinSpy = vi.spyOn(api, 'gameJoin').mockResolvedValue(true as never);
    try {
      const stale = useGames.getState().open(gameId, 'p1', 'play', { tableId: 't-653', parentTableId: null });
      stale.markResyncing();
      stale.endAbsent();
      expect(stale.getState().gameOver).toBeTruthy();

      const path = await resumeRankedGame(gameId, 't-653', '/career/ranked?format=commander');
      expect(path).toBe(`/game/${gameId}`);
      expect(joinSpy).toHaveBeenCalledWith(gameId);
      const fresh = useGames.getState().sessions[gameId];
      expect(fresh).toBeDefined();
      expect(fresh).not.toBe(stale);
      expect(fresh.getState().gameOver).toBeNull();
    } finally {
      useGames.getState().forget(gameId);
      joinSpy.mockRestore();
    }
  });
});
