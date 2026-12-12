import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { deckStorage } from '../../core/decks/DeckStorageService';
import { useDecks } from '../stores/decks';
import { DecksScreen } from './DecksScreen';

vi.mock('../queries', () => ({
  useServerInfo: () => ({ data: { career: false, accounts: false } }),
}));

vi.mock('../stores/deckSyncStatus', () => ({
  useDeckSyncStatus: () => 'idle',
}));

describe('DecksScreen favorites (#567)', () => {
  beforeEach(() => {
    localStorage.clear();
    useDecks.setState({ saved: [], starters: [], metaDecks: [], selectedId: null, loaded: false });
  });

  it('toggles favorite on a deck and shows favorites in their own top row with a star badge', async () => {
    const idA = await deckStorage.saveDeck({ name: 'Alpha', cards: [{ cardName: 'Mountain', amount: 60 }], sideboard: [] }, { forceNew: true });
    const idB = await deckStorage.saveDeck({ name: 'Beta', cards: [{ cardName: 'Forest', amount: 60 }], sideboard: [], favorite: true }, { forceNew: true });
    await useDecks.getState().refresh();
    useDecks.getState().select(idA);

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={client}>
        <MemoryRouter>
          <DecksScreen />
        </MemoryRouter>
      </QueryClientProvider>,
    );

    const favSection = await screen.findByRole('region', { name: 'Favorites' });
    expect(within(favSection).getByText('Beta')).toBeTruthy();
    expect(within(favSection).getByLabelText('Favorite deck')).toBeTruthy();
    expect(within(favSection).queryByText('Alpha')).toBeNull();

    const favButton = screen.getByRole('button', { name: 'Favorite' });
    fireEvent.click(favButton);

    await waitFor(() => {
      expect(within(favSection).getByText('Alpha')).toBeTruthy();
    });
    expect(useDecks.getState().saved.find((d) => d.id === idA)?.favorite).toBe(true);
    expect(useDecks.getState().saved.find((d) => d.id === idB)?.favorite).toBe(true);
  });
});
