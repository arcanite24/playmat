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

  it('defaults to Commander (40 life) when Commander decks are selected and submits Commander Two Player Duel', async () => {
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
        }),
        'matchup',
      );
    });
  });
});
