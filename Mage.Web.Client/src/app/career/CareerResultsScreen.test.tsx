import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, waitFor } from '@testing-library/react';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { CareerGameResult, LadderResult } from '../../protocol/generated/views';
import { api } from '../connection';
import { useSession } from '../stores/session';
import { useCosmetics } from '../ui/cosmeticsCatalog';
import { CareerRewardsScreen } from './CareerResultsScreen';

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
