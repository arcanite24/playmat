import { QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, within } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { beforeEach, describe, expect, test, vi } from 'vitest';
import { api } from '../connection';
import { queryClient } from '../queries';
import { useSession } from '../stores/session';
import { useSettings } from '../stores/settings';
import { setCatalog } from '../ui/cosmeticsCatalog';
import { useCareerLook } from './careerData';
import { CosmeticCollectionScreen } from './CosmeticCollectionScreen';

function renderScreen(initialPath = '/collection') {
  return render(
    <QueryClientProvider client={queryClient}>
      <MemoryRouter initialEntries={[initialPath]}>
        <CosmeticCollectionScreen />
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

describe('CosmeticCollectionScreen', () => {
  beforeEach(() => {
    queryClient.clear();
    useSession.setState({ phase: 'signedIn', userName: 'tester', connection: 'open' });
    useSettings.getState().update({ matCloth: 'default' });
    useCareerLook.setState({ looks: {} });
    setCatalog([
      {
        kind: 'avatar',
        id: 'owl',
        name: 'Owl',
        rarity: 'common',
        sources: [{ kind: 'level', at: 2 }],
      },
      {
        kind: 'avatar',
        id: 'phoenix',
        name: 'Phoenix',
        rarity: 'mythic',
        sources: [{ kind: 'achievement', ref: 'ace', at: 1 }],
      },
      {
        kind: 'playmat',
        id: 'ember-mat',
        name: 'Ember Mat',
        rarity: 'rare',
        price: 400,
        sources: [{ kind: 'shop', at: 400 }],
      },
    ]);
    vi.spyOn(api, 'serverInfo').mockResolvedValue({ accounts: true, career: true, support: true });
    vi.spyOn(api, 'careerLevels').mockResolvedValue({ level: 3, unlocks: [{ kind: 'avatar', id: 'owl' }] });
    vi.spyOn(api, 'careerAchievements').mockResolvedValue([
      { id: 'ace', name: 'Ace', text: 'Win 10 matches', progress: 4, target: 10 },
    ]);
    vi.spyOn(api, 'careerState').mockResolvedValue({ profile: { level: 3, coins: 600 } });
    vi.spyOn(api, 'supportPerks').mockResolvedValue({ perks: [] });
  });

  test('displays catalogue progress, filters missing items, opens unlock details, and equips unlocked pieces', async () => {
    renderScreen();

    // Ensure the outer scroll container wraps the page so vertical scrolling works inside AppShell.main (overflow: hidden)
    const heading = await screen.findByText('Cosmetic Collection');
    const pageEl = heading.closest('[class*="page"]');
    const scrollEl = pageEl?.parentElement;
    expect(scrollEl?.className).toContain('scroll');

    // 3 catalog items + 6 supporter thank-you items = 9 total, 1 unlocked
    expect(await screen.findByText('1 of 9 unlocked')).toBeTruthy();

    // Filter to missing items only
    fireEvent.click(screen.getByRole('button', { name: 'Missing' }));
    expect(screen.queryByRole('button', { name: /Owl/ })).toBeNull();
    expect(screen.getByRole('button', { name: /Phoenix/ })).toBeTruthy();

    // Open locked Phoenix detail modal to see how to unlock
    fireEvent.click(screen.getByRole('button', { name: /Phoenix/ }));
    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).getByText('How to unlock')).toBeTruthy();
    expect(within(dialog).getByText('Win 10 matches')).toBeTruthy();
    expect(within(dialog).getByText('4 / 10')).toBeTruthy();
    expect(within(dialog).getByRole('link', { name: /View Achievements/i }).getAttribute('href')).toBe('/career/progress?tab=achievements');

    // Close dialog via Escape
    fireEvent.keyDown(dialog, { key: 'Escape' });

    // Switch back to Unlocked and equip Owl
    fireEvent.click(screen.getByRole('button', { name: 'Unlocked' }));
    fireEvent.click(screen.getByRole('button', { name: /Owl/ }));
    const owlDialog = await screen.findByRole('dialog');
    fireEvent.click(within(owlDialog).getByRole('button', { name: 'Equip' }));
    expect(useCareerLook.getState().looks.tester?.avatar).toBe('owl');
  });
});
