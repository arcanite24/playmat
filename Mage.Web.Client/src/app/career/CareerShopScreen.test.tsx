// @vitest-environment happy-dom
import { QueryClientProvider } from '@tanstack/react-query';
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { api } from '../connection';
import { queryClient } from '../queries';
import { useSession } from '../stores/session';
import { setCatalog } from '../ui/cosmeticsCatalog';
import { useCareerLook } from './careerData';
import { CareerShopScreen } from './CareerShopScreen';

function renderShop(initialPath = '/career/shop?tab=cosmetics') {
  return render(
    <QueryClientProvider client={queryClient}>
      <MemoryRouter initialEntries={[initialPath]}>
        <CareerShopScreen />
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

describe('CareerShopScreen cosmetics preview modal', () => {
  beforeEach(() => {
    queryClient.clear();
    useSession.setState({ phase: 'signedIn', userName: 'Neri', connection: 'open' });
    useCareerLook.setState({ looks: { neri: { avatar: 'owl', title: null } } });
    setCatalog([
      {
        kind: 'playmat',
        id: 'ember-mat',
        name: 'Ember Mat',
        rarity: 'rare',
        price: 400,
        dye: '#6c2d23',
      },
      {
        kind: 'emote',
        id: 'tavern-pack',
        name: 'Tavern Pack',
        rarity: 'uncommon',
        price: 250,
        stickers: [
          { id: 'cheers', phrase: 'Cheers!' },
          { id: 'gg', phrase: 'Well played!' },
          { id: 'oops', phrase: 'Close call!' },
          { id: 'brb', phrase: 'One moment!' },
        ],
      },
    ]);
    vi.spyOn(api, 'careerState').mockResolvedValue({
      enabled: true,
      profile: { coins: 600, xp: 0, level: 2, collection: true, packTokens: 0 },
    });
    vi.spyOn(api, 'careerLevels').mockResolvedValue({
      level: 2,
      unlocks: [],
    });
  });

  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
  });

  test('opens preview modal from card art and shows full emote pack details and buy action', async () => {
    const buySpy = vi.spyOn(api, 'careerBuyCosmetic').mockResolvedValue({
      coins: 350,
      xp: 0,
      level: 2,
      collection: true,
      packTokens: 0,
    });

    renderShop();

    const previewBtn = await screen.findAllByRole('button', { name: 'Preview Tavern Pack' });
    fireEvent.click(previewBtn[0]);

    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).getByRole('heading', { name: 'Tavern Pack' })).toBeTruthy();
    expect(within(dialog).getByText('Uncommon')).toBeTruthy();
    expect(within(dialog).getByText('Emotes')).toBeTruthy();
    // All four stickers appear in the modal, not just the card's first 3.
    expect(within(dialog).getByText('Cheers!')).toBeTruthy();
    expect(within(dialog).getByText('Well played!')).toBeTruthy();
    expect(within(dialog).getByText('Close call!')).toBeTruthy();
    expect(within(dialog).getByText('One moment!')).toBeTruthy();

    fireEvent.click(within(dialog).getByRole('button', { name: /Buy/i }));
    await waitFor(() => expect(buySpy).toHaveBeenCalledWith('emote', 'tavern-pack'));

    const closeButtons = within(dialog).getAllByRole('button', { name: 'Close' });
    fireEvent.click(closeButtons[closeButtons.length - 1]);
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  });

  test('opens preview modal from the Preview button on a playmat card and closes on Escape', async () => {
    renderShop();

    const triggers = await screen.findAllByRole('button', { name: 'Preview' });
    fireEvent.click(triggers[0]);

    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).getByText('Playmats')).toBeTruthy();

    fireEvent.keyDown(dialog, { key: 'Escape' });
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  });
});
