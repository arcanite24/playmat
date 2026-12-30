import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { describe, expect, test, vi } from 'vitest';
import type { ImageWarmStatus } from '../../protocol/generated/views';
import type { AdminApi } from './AdminScreen';
import { ImagesPage } from './ImagesPage';

function makeApi(initial: ImageWarmStatus) {
  const adminImageWarmStatus = vi.fn(async () => initial);
  const adminImageWarmStart = vi.fn(async (scope?: string | null, sizes?: string[] | null, rate?: number | null) => ({
    ...initial,
    running: true,
    phase: 'decks',
    scope: scope ?? 'decks',
    sizes: sizes ?? ['normal', 'large'],
    rate: rate ?? 4.5,
  }));
  const adminImageWarmStop = vi.fn(async () => ({ ...initial, running: false, phase: 'stopping' }));
  const adminImageWarmSchedule = vi.fn(async (nightly: boolean, scope?: string | null, sizes?: string[] | null, rate?: number | null) => ({
    ...initial,
    nightly,
    scope: scope ?? 'decks',
    sizes: sizes ?? ['normal', 'large'],
    rate: rate ?? 4.5,
  }));
  const api = {
    adminImageWarmStatus,
    adminImageWarmStart,
    adminImageWarmStop,
    adminImageWarmSchedule,
  } as unknown as AdminApi;
  return { api, adminImageWarmStart, adminImageWarmStop, adminImageWarmSchedule };
}

function show(api: AdminApi) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={client}>
      <ImagesPage api={api} />
    </QueryClientProvider>,
  );
}

describe('ImagesPage', () => {
  test('explains when PLAYMAT_IMGCACHE_URL is not configured', async () => {
    const { api } = makeApi({ available: false, running: false, phase: 'idle' });
    show(api);
    expect(await screen.findByText(/PLAYMAT_IMGCACHE_URL/i)).toBeTruthy();
    expect(screen.queryByRole('button', { name: /start warming/i })).toBeNull();
  });

  test('starts warming, saves nightly schedule, and stops a running job', async () => {
    const { api, adminImageWarmStart, adminImageWarmSchedule, adminImageWarmStop } = makeApi({
      available: true,
      running: false,
      phase: 'idle',
      scope: 'decks',
      sizes: ['normal', 'large'],
      rate: 4.5,
      nightly: false,
      deckCards: 1200,
      catalogCards: 29000,
    });
    show(api);
    const startBtn = await screen.findByRole('button', { name: /start warming/i });
    fireEvent.click(startBtn);
    await waitFor(() => expect(adminImageWarmStart).toHaveBeenCalledWith('decks', ['normal', 'large'], 4.5));

    const stopBtn = await screen.findByRole('button', { name: /^stop$/i });
    fireEvent.click(stopBtn);
    await waitFor(() => expect(adminImageWarmStop).toHaveBeenCalledTimes(1));

    fireEvent.click(screen.getByLabelText(/nightly sync/i));
    fireEvent.change(screen.getByLabelText(/scope/i), { target: { value: 'all' } });
    fireEvent.click(screen.getByRole('button', { name: /save schedule/i }));
    await waitFor(() => expect(adminImageWarmSchedule).toHaveBeenCalledWith(true, 'all', ['normal', 'large'], 4.5));
  });
});
