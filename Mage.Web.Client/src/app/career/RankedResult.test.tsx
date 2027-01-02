import { QueryClientProvider } from '@tanstack/react-query';
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { beforeEach, describe, expect, test, vi } from 'vitest';
import { api } from '../connection';
import { registerMessages } from '../i18n';
import career from '../i18n/en/career';
import { queryClient } from '../queries';
import { useGames } from '../stores/games';
import { useSession } from '../stores/session';
import {
  ActiveRankedControls,
  Analytics,
  LadderPrefsPanel,
  LadderQueueOverlay,
  OpponentDeckDialog,
  Recent,
  ResultCard,
  Standing,
} from './CareerRankedScreen';
import { resumeRankedGame, useLadderQueue } from './rankedData';

registerMessages(career);

describe('ResultCard and Ranked UI', () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    queryClient.clear();
    useLadderQueue.getState().reset();
    useSession.setState({ phase: 'signedIn', userName: 'tester' });
  });

  test('a League game says the packs and wildcards it paid', () => {
    render(<ResultCard result={{ tableId: 't', status: 'won', stepBefore: 3, stepAfter: 4, labelBefore: 'Bronze 4', labelAfter: 'Bronze 3', queue: 'league', packs: 1, wildcards: { rare: 1 }, reached: [], cosmetics: [] }} />);
    expect(screen.getByText(/1 League pack · 1 wildcard \(Rare\)/)).toBeTruthy();
  });

  test('an Open game shows no League line', () => {
    render(<ResultCard result={{ tableId: 't', status: 'lost', stepBefore: 0, stepAfter: 0, reached: [], cosmetics: [], tokens: 0 }} />);
    expect(screen.queryByText(/League pack/)).toBeNull();
  });

  test('hides AI deck name by default on ResultCard and Recent and shows origin badges', () => {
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
            opponentKind: 'ghost',
            ghostOwner: 'Alice',
            opponent: { botId: 'bot-1', name: 'Brann Blackwood', deckName: 'Banner Humans', opponentKind: 'ghost', ghostOwner: 'Alice' },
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
              opponentKind: 'human',
              opponent: { botId: 'bot-1', name: 'Brann Blackwood', deckName: 'Banner Humans' },
            }],
          }}
          onInspect={onInspect}
        />
      </>,
    );
    expect(screen.getAllByText(/Brann Blackwood/).length).toBeGreaterThanOrEqual(2);
    expect(screen.queryByText(/Banner Humans/)).toBeNull();
    expect(screen.getByText('Community Ghost · Alice')).toBeTruthy();
    expect(screen.getByText('Challenger')).toBeTruthy();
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

  test('LadderPrefsPanel renders all 3 player toggles and fires updates', () => {
    const onChange = vi.fn();
    render(
      <LadderPrefsPanel
        prefs={{ preferHumans: true, fastPacing: false, shareRankedGhosts: false }}
        onChange={onChange}
      />,
    );
    expect(screen.getByRole('radio', { name: 'Humans first (10s)' }).getAttribute('aria-checked')).toBe('true');
    fireEvent.click(screen.getByRole('radio', { name: 'Instant bot' }));
    expect(onChange).toHaveBeenCalledWith({ preferHumans: false });

    const fastBox = screen.getByRole('checkbox', { name: /Fast bot pacing/i }) as HTMLInputElement;
    expect(fastBox.checked).toBe(false);
    fireEvent.click(fastBox);
    expect(onChange).toHaveBeenCalledWith({ fastPacing: true });

    const ghostBox = screen.getByRole('checkbox', { name: /Share winning decks as ladder ghosts/i }) as HTMLInputElement;
    expect(ghostBox.checked).toBe(false);
    fireEvent.click(ghostBox);
    expect(onChange).toHaveBeenCalledWith({ shareRankedGhosts: true });
  });

  test('LadderQueueOverlay shows live searching overlay with Cancel and transitions to blind Versus reveal', async () => {
    const cancelSpy = vi.spyOn(api, 'ladderQueueCancel').mockResolvedValue(true);
    render(<LadderQueueOverlay />);

    act(() => {
      useLadderQueue.setState({
        phase: 'searching',
        format: 'standard',
        queue: 'open',
        pod: false,
        waitSecs: 10,
        elapsedSecs: 3,
        startedAt: Date.now() - 3000,
        kicker: 'Ranked · Gold 2',
        deck: { name: 'Mono-Red Aggro', colors: 'R' },
        stakes: ['A win is a pip'],
        matched: null,
        error: null,
      });
    });

    expect(screen.getByText('Searching for opponent...')).toBeTruthy();
    expect(screen.getByText(/Elapsed 0:03/)).toBeTruthy();

    act(() => {
      useLadderQueue.setState({
        phase: 'matched',
        matched: {
          tableId: 'tbl-9',
          format: 'standard',
          queue: 'open',
          opponentKind: 'ghost',
          ghostOwner: 'Mira',
          opponent: { name: 'Vex Ironhand', avatar: 'owl', colors: 'UB', title: 'shadow-mage' },
        },
      });
    });

    expect(screen.getByText('Vex Ironhand')).toBeTruthy();
    expect(screen.getByText('Community Ghost · Mira')).toBeTruthy();
    expect(screen.getByText('Match found. Entering table...')).toBeTruthy();

    act(() => {
      useLadderQueue.setState({ phase: 'searching', startedAt: Date.now(), elapsedSecs: 0 });
    });
    fireEvent.click(screen.getByRole('button', { name: 'Cancel search' }));
    await waitFor(() => expect(cancelSpy).toHaveBeenCalledTimes(1));
    expect(useLadderQueue.getState().phase).toBe('idle');
  });

  test('OpponentDeckDialog switches across all 3 Commander Pod opponent decks and shows origin badges', async () => {
    vi.spyOn(api, 'ladderGameDeck').mockResolvedValue({
      gameId: 'pod-1',
      opponentName: 'Sera',
      deckName: 'Atraxa Proliferate',
      opponentKind: 'pilot',
      podDecks: [
        {
          botId: 'b1',
          opponentName: 'Sera',
          deckName: 'Atraxa Proliferate',
          opponentKind: 'pilot',
          archetype: 'midrange',
          colors: 'WUBG',
          main: [{ name: 'Sol Ring', amount: 1 }],
          sideboard: [{ name: 'Atraxa, Praetors\' Voice', amount: 1 }],
        },
        {
          botId: 'b2',
          opponentName: 'Dax',
          deckName: 'Krenko Mob',
          opponentKind: 'ghost',
          ghostOwner: 'Neri',
          archetype: 'aggro',
          colors: 'R',
          main: [{ name: 'Goblin Guide', amount: 1 }],
          sideboard: [{ name: 'Krenko, Mob Boss', amount: 1 }],
        },
        {
          botId: 'b3',
          opponentName: 'Orin',
          deckName: 'Talrand Tempo',
          opponentKind: 'human',
          archetype: 'tempo',
          colors: 'U',
          main: [{ name: 'Counterspell', amount: 1 }],
          sideboard: [{ name: 'Talrand, Sky Summoner', amount: 1 }],
        },
      ],
    });

    render(
      <QueryClientProvider client={queryClient}>
        <OpponentDeckDialog gameId="pod-1" onClose={() => {}} />
      </QueryClientProvider>,
    );

    await waitFor(() => expect(screen.getByRole('button', { name: /Sol Ring/i })).toBeTruthy());
    expect(screen.getByText('Pilot')).toBeTruthy();

    fireEvent.click(screen.getByRole('tab', { name: 'Seat 2: Dax' }));
    expect(screen.getByRole('button', { name: /Goblin Guide/i })).toBeTruthy();
    expect(screen.getByText('Community Ghost · Neri')).toBeTruthy();

    fireEvent.click(screen.getByRole('tab', { name: 'Seat 3: Orin' }));
    expect(screen.getByRole('button', { name: /Counterspell/i })).toBeTruthy();
    expect(screen.getByText('Challenger')).toBeTruthy();
  });

  test('Standing and Analytics display seasonal contract rewards and recurring season-end payouts', () => {
    render(
      <>
        <Standing
          state={{
            format: 'standard',
            queue: 'open',
            rank: 'gold',
            label: 'Gold 2',
            step: 42,
            nextRewardRank: 'platinum',
            nextRewardCoins: 300,
            nextRewardToken: true,
            seasonEndPreview: { coins: 500, tokens: 1, packs: 0, mythicWildcards: 0 },
          }}
        />
        <Analytics
          state={{
            contracts: [
              { id: 'versatile', progress: 3, target: 3, done: true, claimed: true, coins: 200, xp: 120, tokens: 1 },
            ],
          }}
        />
      </>,
    );

    expect(screen.getByText(/Next reward at Platinum: 300 coins · 1 capsule token/)).toBeTruthy();
    expect(screen.getByText(/Season-end payout at current peak: 500 coins · 1 capsule token/)).toBeTruthy();

    fireEvent.click(screen.getByRole('tab', { name: 'Milestones' }));
    expect(screen.getByText(/200 coins · 120 XP · 1 capsule token/)).toBeTruthy();
    expect(screen.getByText('Claimed')).toBeTruthy();
  });
});
