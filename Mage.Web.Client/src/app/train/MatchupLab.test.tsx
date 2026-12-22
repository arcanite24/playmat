import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { deckStorage } from '../../core/decks/DeckStorageService';
import { api } from '../connection';
import { useDecks } from '../stores/decks';
import { MatchupLab } from './MatchupLab';

vi.mock('../connection', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../connection')>();
  return {
    ...actual,
    api: {
      ...actual.api,
      soloBatchJobs: vi.fn(async () => []),
      soloBatchSubmit: vi.fn(async (spec) => ({ id: 'j1', status: 'queued', games: spec.games, done: 0, gameType: spec.gameType })),
      soloBatchCancel: vi.fn(async () => true),
    },
  };
});

vi.mock('../queries', () => ({
  queryClient: { invalidateQueries: vi.fn() },
  useServerState: () => ({ data: { playerTypes: ['COMPUTER_MAD'] } }),
}));

describe('MatchupLab Commander format (#594)', () => {
  beforeEach(() => {
    localStorage.clear();
    vi.clearAllMocks();
    useDecks.setState({ saved: [], starters: [], metaDecks: [], selectedId: null, loaded: false });
  });

  it('keeps Commander and constructed duels at two seats by default', async () => {
    const idA = await deckStorage.saveDeck({
      name: 'Cmdr A',
      format: 'Variant Magic - Commander',
      cards: [{ cardName: 'Forest', amount: 99 }],
      sideboard: [{ cardName: 'Isamaru, Hound of Konda', amount: 1 }],
    }, { forceNew: true });
    const idB = await deckStorage.saveDeck({
      name: 'Cmdr B',
      format: 'Variant Magic - Commander',
      cards: [{ cardName: 'Mountain', amount: 99 }],
      sideboard: [{ cardName: 'Zurgo Bellstriker', amount: 1 }],
    }, { forceNew: true });
    await useDecks.getState().refresh();

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={client}>
        <MemoryRouter>
          <MatchupLab />
        </MemoryRouter>
      </QueryClientProvider>,
    );

    fireEvent.change(screen.getByLabelText('Deck A'), { target: { value: idA } });
    fireEvent.change(screen.getByLabelText('Deck B'), { target: { value: idB } });

    const formatSelect = screen.getByLabelText('Format') as HTMLSelectElement;
    expect(formatSelect.value).toBe('commander');

    fireEvent.click(screen.getByRole('button', { name: 'Run the games' }));
    await waitFor(() => {
      expect(api.soloBatchSubmit).toHaveBeenCalledWith(
        expect.objectContaining({
          gameType: 'Commander Two Player Duel',
          deckType: 'Variant Magic - Commander',
          maxTurns: 30,
        }),
        'matchup',
      );
    });

    fireEvent.change(formatSelect, { target: { value: 'duel' } });
    fireEvent.click(screen.getByRole('button', { name: 'Run the games' }));
    await waitFor(() => {
      expect(api.soloBatchSubmit).toHaveBeenLastCalledWith(
        expect.objectContaining({
          gameType: 'Two Player Duel',
          deckType: 'Constructed - Freeform',
          maxTurns: 30,
        }),
        'matchup',
      );
    });
  });

  it('requires a deck in each selected seat and submits a four-player Commander game', async () => {
    const ids = await Promise.all(['One', 'Two', 'Three', 'Four'].map((name) => deckStorage.saveDeck({
      name,
      format: 'Variant Magic - Commander',
      cards: [{ cardName: 'Plains', amount: 99 }],
      sideboard: [{ cardName: 'Isamaru, Hound of Konda', amount: 1 }],
    }, { forceNew: true })));
    const duelId = await deckStorage.saveDeck({
      name: 'Standard',
      format: 'Constructed - Standard',
      cards: [{ cardName: 'Plains', amount: 60 }],
      sideboard: [],
    }, { forceNew: true });
    await useDecks.getState().refresh();
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(<QueryClientProvider client={client}><MemoryRouter><MatchupLab /></MemoryRouter></QueryClientProvider>);

    fireEvent.change(screen.getByLabelText('Deck A'), { target: { value: ids[0] } });
    fireEvent.change(screen.getByLabelText('Seats'), { target: { value: '4' } });
    fireEvent.change(screen.getByLabelText('Deck B'), { target: { value: ids[1] } });
    fireEvent.change(screen.getByLabelText('Deck C'), { target: { value: ids[2] } });
    const run = screen.getByRole<HTMLButtonElement>('button', { name: 'Run the games' });
    expect(run.disabled).toBe(true);

    // swapping A and B to non-Commander decks after selecting 4 seats keeps the Commander pod form active
    fireEvent.change(screen.getByLabelText('Deck A'), { target: { value: duelId } });
    fireEvent.change(screen.getByLabelText('Deck B'), { target: { value: duelId } });
    expect((screen.getByLabelText('Format') as HTMLSelectElement).value).toBe('commander');
    expect(screen.getByLabelText('Deck C')).toBeTruthy();
    expect(screen.getByLabelText('Deck D')).toBeTruthy();
    fireEvent.change(screen.getByLabelText('Deck A'), { target: { value: ids[0] } });
    fireEvent.change(screen.getByLabelText('Deck B'), { target: { value: ids[1] } });

    fireEvent.change(screen.getByLabelText('Deck D'), { target: { value: ids[3] } });
    fireEvent.click(run);
    await waitFor(() => {
      expect(api.soloBatchSubmit).toHaveBeenLastCalledWith(expect.objectContaining({
        gameType: 'Commander Free For All',
        deckType: 'Variant Magic - Commander',
        maxTurns: 60,
        extraSeats: [
          expect.objectContaining({ name: 'Three', deck: expect.objectContaining({ name: 'Three' }) }),
          expect.objectContaining({ name: 'Four', deck: expect.objectContaining({ name: 'Four' }) }),
        ],
        minePuzzles: false,
      }), 'matchup');
    });

    fireEvent.change(screen.getByLabelText('Seats'), { target: { value: '2' } });
    expect(screen.queryByLabelText('Deck C')).toBeNull();
    const turnLimit = screen.getByRole<HTMLSelectElement>('combobox', { name: 'Turn limit per game' });
    expect(turnLimit.value).toBe('30');
    fireEvent.change(turnLimit, { target: { value: '45' } });
    fireEvent.click(run);
    await waitFor(() => {
      const lastSpec = vi.mocked(api.soloBatchSubmit).mock.lastCall?.[0];
      expect(lastSpec?.gameType).toBe('Commander Two Player Duel');
      expect(lastSpec?.extraSeats).toBeUndefined();
      expect(lastSpec?.maxTurns).toBe(45);
    });
  });

  it('attributes wins and replays to an extra seat without using the duel verdict', async () => {
    vi.mocked(api.soloBatchJobs).mockResolvedValueOnce([{
      id: 'pod', kind: 'matchup', gameType: 'Commander Free For All', status: 'done', games: 5, done: 5,
      nameA: 'One', nameB: 'Two', seatNames: ['One', 'Two', 'Three'],
      result: {
        winsA: 1, winsB: 0, winsBySeat: [1, 0, 2], draws: 1, errors: 1, turns: 40,
        closest: [{ n: 2, winner: 'C', turns: 10, replayId: 'replay-3' }],
      },
    }]);
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(<QueryClientProvider client={client}><MemoryRouter><MatchupLab /></MemoryRouter></QueryClientProvider>);

    expect(await screen.findByText('C: Three (2 won, 50%)')).toBeTruthy();
    expect(screen.getByText('4 games played')).toBeTruthy();
    expect(screen.getByText('1 game failed')).toBeTruthy();
    expect(screen.getByRole('button', { name: /C: Three won/ })).toBeTruthy();
    expect(screen.queryByText(/95% range/)).toBeNull();
  });
});
