import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { afterEach, beforeEach, describe, expect, it, test, vi } from 'vitest';
import type { CareerGameResult, LadderResult } from '../../protocol/generated/views';
import { api } from '../connection';
import { registerMessages } from '../i18n';
import career from '../i18n/en/career';
import { queryClient } from '../queries';
import { useSession } from '../stores/session';
import { useCosmetics } from '../ui/cosmeticsCatalog';
import { CareerRewardsScreen, Results } from './CareerResultsScreen';
import { useCeremonies } from './ceremonies';

registerMessages(career);

function renderRewards(back = '/career/ranked?format=commander') {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const path = `/career/rewards?game=table-1&career=1&back=${encodeURIComponent(back)}`;
  return render(
    <QueryClientProvider client={client}>
      <MemoryRouter initialEntries={[path]}>
        <Routes>
          <Route path="/career/rewards" element={<CareerRewardsScreen />} />
        </Routes>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

describe('CareerRewardsScreen opponent resolution', () => {
  beforeEach(() => {
    useSession.setState({ phase: 'signedIn', userName: 'Alice' });
    vi.spyOn(api, 'careerState').mockResolvedValue({ profile: { coins: 100, xp: 1000, showProgress: true } });
    vi.spyOn(api, 'careerOpponents').mockResolvedValue([]);
    vi.spyOn(api, 'careerCommanderOpponents').mockResolvedValue([]);
    useCosmetics.setState({
      items: [{ kind: 'avatar', id: 'owl', name: 'Owl', path: 'M0 0' }],
      byKey: new Map([['avatar:owl', { kind: 'avatar', id: 'owl', name: 'Owl', path: 'M0 0' }]]),
    });
  });

  afterEach(() => {
    useCosmetics.setState({ items: [], byKey: new Map() });
    vi.restoreAllMocks();
  });

  it('resolves raw ladder bot slugs via ladderResult into persona and deck name', async () => {
    const result: CareerGameResult = {
      gameKey: 'table-1',
      kind: 'career',
      career: true,
      won: true,
      opponent: 'commander-signature-s5',
      coins: 45,
      xp: 125,
    };
    const ladder: LadderResult = {
      tableId: 'table-1',
      opponent: {
        botId: 'commander-signature-s5',
        name: 'Lord Cassian',
        deckName: "The Queen's Court",
        colors: 'WBR',
        keyCards: ['Queen Marchesa'],
      },
    };
    vi.spyOn(api, 'careerGameResult').mockResolvedValue(result);
    vi.spyOn(api, 'ladderResult').mockResolvedValue(ladder);

    renderRewards();
    await waitFor(() => {
      expect(screen.getByText("Victory against Lord Cassian (The Queen's Court)")).toBeTruthy();
    });
  });

  it('falls back to Victory against the AI instead of printing a raw bot slug when ladderResult is empty', async () => {
    const result: CareerGameResult = {
      gameKey: 'table-1',
      kind: 'career',
      career: true,
      won: true,
      opponent: 'commander-signature-s5',
      coins: 45,
      xp: 125,
    };
    vi.spyOn(api, 'careerGameResult').mockResolvedValue(result);
    vi.spyOn(api, 'ladderResult').mockResolvedValue(null as unknown as LadderResult);

    renderRewards();
    await waitFor(() => {
      expect(screen.getByText('Victory against the AI')).toBeTruthy();
    });
    expect(screen.queryByText(/commander-signature-s5/)).toBeNull();
  });

  it('shows the opponent avatar on the results banner when ladderResult includes one (#676)', async () => {
    const result: CareerGameResult = {
      gameKey: 'table-2',
      kind: 'career',
      career: true,
      won: true,
      opponent: 'commander-signature-s5',
      coins: 45,
      xp: 125,
    };
    const ladder: LadderResult = {
      tableId: 'table-2',
      opponent: {
        botId: 'commander-signature-s5',
        name: 'Lord Cassian',
        avatar: 'owl',
        deckName: "The Queen's Court",
        colors: 'WBR',
        keyCards: ['Queen Marchesa'],
      },
    };
    vi.spyOn(api, 'careerGameResult').mockResolvedValue(result);
    vi.spyOn(api, 'ladderResult').mockResolvedValue(ladder);

    const { container } = renderRewards();
    await waitFor(() => {
      expect(screen.getByText("Victory against Lord Cassian (The Queen's Court)")).toBeTruthy();
    });
    const img = container.querySelector('img[src*="/career-art/avatar/owl.webp"]');
    expect(img).not.toBeNull();
  });
});

describe('CareerResultsScreen (Ranked post-game)', () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    queryClient.clear();
    useSession.setState({ phase: 'signedIn', userName: 'tester' });
    useCeremonies.setState({ queue: [] });
  });

  test('shows Ranked opponent persona, origin badge, rank movement, and fires rank-up ceremony', async () => {
    render(
      <QueryClientProvider client={queryClient}>
        <MemoryRouter>
          <Results
            back="/career/ranked?format=standard"
            result={{
              gameKey: 'ranked-g1',
              career: true,
              kind: 'ladder',
              won: true,
              coins: 45,
              xp: 70,
              levelBefore: 4,
              levelAfter: 4,
              xpIntoLevel: 120,
              xpForNext: 200,
              opponent: 'Kira Vance',
              opponentAvatar: 'owl',
              opponentColors: 'UR',
              opponentKind: 'ghost',
              ghostOwner: 'Alice',
              opponentTitle: 'storm-caller',
              ranked: {
                tableId: 'ranked-g1',
                format: 'standard',
                queue: 'open',
                status: 'won',
                stepBefore: 15,
                stepAfter: 16,
                labelBefore: 'Bronze 1',
                labelAfter: 'Silver 4',
                reached: ['silver'],
                tokens: 1,
              },
            }}
          />
        </MemoryRouter>
      </QueryClientProvider>,
    );

    expect(screen.getByText('Victory against Kira Vance')).toBeTruthy();
    expect(screen.queryByText('Victory against the AI')).toBeNull();
    expect(screen.getByText('Community Ghost · Alice')).toBeTruthy();
    expect(screen.getByText('Storm caller')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: 'Skip' }));

    expect(screen.getByText('Silver 4')).toBeTruthy();
    expect(screen.getByText('Up to Silver 4')).toBeTruthy();
    expect(screen.getByText('Reached Silver for the first time')).toBeTruthy();

    await waitFor(() => {
      const moments = useCeremonies.getState().queue;
      expect(moments).toHaveLength(1);
      expect(moments[0].kicker).toBe('Rank promotion');
      expect(moments[0].title).toBe('Silver 4');
    });
  });

  test('fires tier-up ceremony on tier promotion and shows Challenger badge for human opponents', async () => {
    render(
      <QueryClientProvider client={queryClient}>
        <MemoryRouter>
          <Results
            back="/career/ranked?format=modern"
            result={{
              gameKey: 'ranked-g2',
              career: true,
              kind: 'ladder',
              won: true,
              coins: 55,
              xp: 95,
              opponent: 'Neri',
              opponentKind: 'human',
              ranked: {
                tableId: 'ranked-g2',
                format: 'modern',
                queue: 'bo3',
                status: 'won',
                stepBefore: 3,
                stepAfter: 4,
                labelBefore: 'Bronze 4',
                labelAfter: 'Bronze 3',
              },
            }}
          />
        </MemoryRouter>
      </QueryClientProvider>,
    );

    expect(screen.getByText('Victory against Neri')).toBeTruthy();
    expect(screen.getByText('Challenger')).toBeTruthy();
    expect(screen.queryByText('Victory against the AI')).toBeNull();

    fireEvent.click(screen.getByRole('button', { name: 'Skip' }));

    await waitFor(() => {
      const moments = useCeremonies.getState().queue;
      expect(moments).toHaveLength(1);
      expect(moments[0].kicker).toBe('Tier up');
      expect(moments[0].title).toBe('Bronze 3');
    });
  });
});
