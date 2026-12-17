import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { afterEach, describe, expect, test, vi } from 'vitest';
import { DISCORD_URL } from '../brand';
import { UpdatesScreen, type UpdateEntry } from './UpdatesScreen';

const FIXTURE: UpdateEntry[] = [
  {
    slug: 'atelier-treatments',
    title: 'Card Treatments and Living Boards',
    date: '2026-12-16',
    dateLabel: '16 Dec 2026',
    tag: 'Feature Update',
    version: 'Dec 2026',
    summary: 'WebGL2 finishes and living board motion.',
    hero: '/updates/images/2026-12-atelier/atraxa-diorama.webp',
    heroAlt: 'Atraxa diorama',
    heroFit: 'contain',
    bentoHtml: '<section class="bento"><div class="bento-tile span-12"><h3>WebGL2 finishes</h3></div></section>',
    bodyHtml: '<section class="bento"><div class="bento-tile span-12"><h3>WebGL2 finishes</h3></div></section><p>Full details here.</p>',
  },
  {
    slug: 'playmat-0-4-0',
    title: 'Playmat 0.4.0',
    date: '2026-11-28',
    dateLabel: '28 Nov 2026',
    tag: 'Release',
    version: 'v0.4.0',
    summary: 'Commander Career and Mana@Home.',
    hero: '/updates/images/site/assets/screens/career.webp',
    heroAlt: 'Career screen',
    heroFit: 'cover',
    bentoHtml: '<section class="bento"><div class="bento-tile span-12"><h3>Commander Career</h3></div></section>',
    bodyHtml: '<p>Release body for 0.4.0.</p>',
  },
];

describe('UpdatesScreen', () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  test('renders featured bento, archive filters, and Discord button on /updates', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue({ ok: true, json: async () => FIXTURE }));

    render(
      <MemoryRouter initialEntries={['/updates']}>
        <Routes>
          <Route path="/updates" element={<UpdatesScreen />} />
          <Route path="/updates/:slug" element={<UpdatesScreen />} />
        </Routes>
      </MemoryRouter>,
    );

    await waitFor(() => {
      expect(screen.getByText('WebGL2 finishes')).toBeTruthy();
    });

    const discordLink = screen.getByRole('link', { name: /join discord/i });
    expect(discordLink.getAttribute('href')).toBe(DISCORD_URL);

    // Filter to Release only
    fireEvent.click(screen.getByRole('button', { name: 'Release' }));
    expect(screen.getByText('Commander Career and Mana@Home.')).toBeTruthy();
    expect(screen.queryByRole('link', { name: 'Card Treatments and Living Boards' })).toBeTruthy();
  });

  test('renders standalone post body and pager on /updates/:slug', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue({ ok: true, json: async () => FIXTURE }));

    render(
      <MemoryRouter initialEntries={['/updates/atelier-treatments']}>
        <Routes>
          <Route path="/updates" element={<UpdatesScreen />} />
          <Route path="/updates/:slug" element={<UpdatesScreen />} />
        </Routes>
      </MemoryRouter>,
    );

    await waitFor(() => {
      expect(screen.getByText('Full details here.')).toBeTruthy();
    });

    expect(screen.getByRole('link', { name: /earlier update.*playmat 0\.4\.0/i })).toBeTruthy();
  });
});
