// @vitest-environment happy-dom
import { QueryClientProvider } from '@tanstack/react-query';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { api } from '../connection';
import { queryClient } from '../queries';
import { useCoach } from '../stores/coach';
import { useDecks } from '../stores/decks';
import { DEFAULT_AI_OPTIONS, usePlay } from '../stores/play';
import { useSession } from '../stores/session';
import { HomeScreen, PLAY_FREE_MODE_KEY, PLAY_MODE_KEY } from './HomeScreen';

function renderHome() {
  return render(
    <QueryClientProvider client={queryClient}>
      <MemoryRouter initialEntries={['/']}>
        <HomeScreen />
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

describe('HomeScreen Play panel persistence', () => {
  beforeEach(() => {
    localStorage.clear();
    queryClient.clear();
    useSession.setState({ phase: 'signedIn', userName: 'Neri', connection: 'open' });
    useCoach.setState({ firstGameDone: true });
    usePlay.setState({ phase: 'idle', error: null, aiOptions: { ...DEFAULT_AI_OPTIONS } });
    useDecks.setState({
      loaded: true,
      selectedId: 'deck-1',
      saved: [
        {
          id: 'deck-1',
          name: 'Burn',
          format: 'Modern',
          cardCount: 60,
          colors: ['R'],
          updatedAt: 1,
        } as never,
      ],
      starters: [],
      metaDecks: [
        {
          file: 'modern/burn.dck',
          name: 'Modern Burn',
          format: 'modern',
          deckType: 'Constructed - Modern',
          colors: 'R',
        } as never,
      ],
    });
    vi.spyOn(api, 'serverInfo').mockResolvedValue({ accounts: true, career: true });
    vi.spyOn(api, 'accountEmailStatus').mockResolvedValue({ email: '', verified: true, mail: false });
  });

  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
    localStorage.clear();
  });

  test('persists selected queue and Free Play sub-mode across remounts', async () => {
    const first = renderHome();
    await screen.findByRole('radio', { name: 'Ranked' });

    fireEvent.click(screen.getByRole('radio', { name: 'Format deck' }));
    expect(localStorage.getItem(PLAY_FREE_MODE_KEY)).toBe('"meta"');
    expect(localStorage.getItem(PLAY_MODE_KEY)).toBe('"meta"');

    fireEvent.click(screen.getByRole('radio', { name: 'Ranked' }));
    expect(localStorage.getItem(PLAY_MODE_KEY)).toBe('"ranked"');
    expect(localStorage.getItem(PLAY_FREE_MODE_KEY)).toBe('"meta"');

    first.unmount();

    // Remount restores Ranked and preserves Format deck as the last Free Play sub-mode.
    renderHome();
    const ranked = await screen.findByRole('radio', { name: 'Ranked' });
    expect(ranked.getAttribute('aria-checked')).toBe('true');

    fireEvent.click(screen.getByRole('radio', { name: 'Free play' }));
    expect(screen.getByRole('radio', { name: 'Format deck' }).getAttribute('aria-checked')).toBe('true');
    expect(localStorage.getItem(PLAY_MODE_KEY)).toBe('"meta"');
  });

  test('falls back to saved Free Play sub-mode when Career queues are disabled without overwriting preference', async () => {
    localStorage.setItem(PLAY_MODE_KEY, JSON.stringify('ranked'));
    localStorage.setItem(PLAY_FREE_MODE_KEY, JSON.stringify('practice'));
    vi.spyOn(api, 'serverInfo').mockResolvedValue({ accounts: true, career: false });

    renderHome();
    const practice = await screen.findByRole('radio', { name: 'Practice' });
    expect(practice.getAttribute('aria-checked')).toBe('true');
    expect(localStorage.getItem(PLAY_MODE_KEY)).toBe('"ranked"');
  });

  test('reflects persisted AI options in the Play panel summary', async () => {
    usePlay.getState().setAiOptions({
      aiSource: 'server',
      skill: 8,
      winsNeeded: 2,
      rules: 'deck',
    });

    renderHome();
    expect(await screen.findByText(/best of three/i)).toBeTruthy();
    expect(screen.getByText(/your deck's format/i)).toBeTruthy();
  });
});
