import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { LadderState } from '../../protocol/generated/views';
import { api } from '../connection';
import { useDecks } from '../stores/decks';
import { useSession } from '../stores/session';
import { CareerRankedScreen } from './CareerRankedScreen';

const FORMATS = ['standard', 'pioneer', 'modern', 'commander', 'pauper', 'brawl', 'legacy'];

function makeState(format: string, overrides: Partial<LadderState> = {}): LadderState {
  return {
    formats: FORMATS,
    rank: 'mythic',
    label: 'Mythic',
    step: 80,
    pipsPerTier: 4,
    mythicRating: 1822,
    won: 10,
    lost: 2,
    drew: 0,
    floorLabel: 'Mythic',
    recent: [
      {
        id: `t-${format}`,
        status: 'won',
        deck: 'Domain Zoo',
        turns: 7,
        botArchetype: 'midrange',
        inspectable: true,
        opponent: { botId: 'bot-1', name: 'Ansel Copperfield', deckName: 'Secret Deck Name' },
      },
    ],
    ...overrides,
  };
}

function renderRanked(initial = '/career/ranked?format=modern') {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={client}>
      <MemoryRouter initialEntries={[initial]}>
        <Routes>
          <Route path="/career/ranked" element={<CareerRankedScreen />} />
        </Routes>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

describe('CareerRankedScreen layout stability', () => {
  beforeEach(() => {
    localStorage.clear();
    localStorage.setItem('playmat.ranked.welcomed', JSON.stringify(['alice']));
    useSession.setState({ phase: 'signedIn', userName: 'Alice' });
    useDecks.setState({ loaded: true, saved: [], starters: [] });
    vi.spyOn(api, 'careerState').mockResolvedValue({ enabled: true, profile: { coins: 100, xp: 1000, showProgress: true } });
    vi.spyOn(api, 'ladderOpponent').mockResolvedValue({ botId: 'bot-1', name: 'Ansel Copperfield', deckHidden: true });
    vi.spyOn(api, 'ladderMythicStandings').mockResolvedValue([]);
    vi.spyOn(api, 'deckValidate').mockResolvedValue({ valid: true, errors: [] } as never);
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('places Format tabs before Queue tabs and keeps fixed queue label on Brawl and Limited', async () => {
    vi.spyOn(api, 'ladderState').mockImplementation(async (format) => makeState(format));
    renderRanked('/career/ranked?format=modern');

    await waitFor(() => {
      expect(screen.getByText('Ansel Copperfield')).toBeTruthy();
    });

    const tablists = screen.getAllByRole('tablist');
    expect(tablists[0].getAttribute('aria-label')).toBe('Formats');
    expect(tablists[1].getAttribute('aria-label')).toBe('Queues');

    fireEvent.click(screen.getByRole('tab', { name: 'Brawl' }));
    await waitFor(() => {
      expect(screen.queryByRole('tablist', { name: 'Queues' })).toBeNull();
      expect(screen.getByText('Bo1')).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('tab', { name: 'Limited' }));
    await waitFor(() => {
      expect(screen.getByText('Sealed & Draft')).toBeTruthy();
      expect(screen.getByRole('link', { name: 'Open Sealed & Draft' })).toBeTruthy();
    });
  });

  it('keeps previous standing and recent rows mounted while the next format loads', async () => {
    let resolvePioneer: (value: LadderState) => void = () => undefined;
    vi.spyOn(api, 'ladderState').mockImplementation((format) => {
      if (format === 'pioneer') {
        return new Promise<LadderState>((resolve) => {
          resolvePioneer = resolve;
        });
      }
      return Promise.resolve(makeState(format));
    });

    renderRanked('/career/ranked?format=modern');
    await waitFor(() => {
      expect(screen.getByText('Ansel Copperfield')).toBeTruthy();
      expect(screen.getByText('Midrange')).toBeTruthy();
      expect(screen.queryByText('Secret Deck Name')).toBeNull();
      expect(screen.getByRole('button', { name: 'Inspect deck' })).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('tab', { name: 'Pioneer' }));

    // While Pioneer is still loading, Modern data remains visible (no collapse to "Loading...")
    expect(screen.getByText('Ansel Copperfield')).toBeTruthy();
    expect(screen.queryByText('Loading…')).toBeNull();

    resolvePioneer(makeState('pioneer', { recent: [{ id: 't-pioneer', status: 'lost', deck: 'Phoenix', opponent: { botId: 'bot-2', name: 'Cato Oakhart' } }] }));
    await waitFor(() => {
      expect(screen.getByText('Cato Oakhart')).toBeTruthy();
    });
  });
});
