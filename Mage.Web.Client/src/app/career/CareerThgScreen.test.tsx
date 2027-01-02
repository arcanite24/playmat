// @vitest-environment happy-dom
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { api } from '../connection';
import { useDecks } from '../stores/decks';
import { useSession } from '../stores/session';
import { CareerThgScreen } from './CareerThgScreen';

function renderThg() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={client}>
      <MemoryRouter initialEntries={['/challenges/thg']}>
        <Routes>
          <Route path="/challenges/thg" element={<CareerThgScreen />} />
        </Routes>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

describe('CareerThgScreen (#688)', () => {
  beforeEach(() => {
    useSession.setState({ phase: 'signedIn', userName: 'Alice' });
    useDecks.setState({
      loaded: true,
      starters: [],
      saved: [
        { id: 'd-cmd', name: 'Atraxa Brew', format: 'Variant Magic - Commander', cardCount: 100, colors: ['W', 'U', 'B', 'G'], updatedAt: 1, note: '', cover: null, starter: null, tags: [], draft: false },
        { id: 'd-mod', name: 'Burn Deck', format: 'Constructed - Modern', cardCount: 60, colors: ['R'], updatedAt: 2, note: '', cover: null, starter: null, tags: [], draft: false },
      ],
    });
    vi.spyOn(api, 'careerState').mockResolvedValue({ enabled: true, profile: { coins: 100, xp: 0, showProgress: true } });
    vi.spyOn(api, 'metaLibrary').mockResolvedValue([
      { id: 'modern', name: 'Modern', decks: [{ name: 'Meta Burn', file: 'modern/burn.dck' }] },
      { id: 'commander', name: 'Commander', decks: [{ name: 'Meta Dragons', file: 'commander/dragons.dck' }] },
    ] as never);
    vi.spyOn(api, 'careerThg').mockResolvedValue({
      partners: [
        { id: 'boros', name: 'Boros Vanguard', archetype: 'Aggro', commander: false, text: 'Fast pressure.' },
        { id: 'azorius', name: 'Azorius Tactician', archetype: 'Control', commander: false, text: 'Control shell.' },
        { id: 'selesnya-cmd', name: 'Trostani Vanguard', archetype: 'Tokens', commander: true, text: 'Token engine.' },
      ],
      pairs: [
        {
          id: 'guild-clash',
          name: 'The Guild Clash',
          commander: false,
          teamLife: 30,
          text: 'Gruul meets Dimir.',
          // Backend JSON sends enemy objects while the generated TS type says string[].
          enemies: [
            { name: 'Gruul Brawler', deck: 'gruul.dck', skill: 5 },
            { name: 'Dimir Schemer', deck: 'dimir.dck', skill: 5 },
          ] as unknown as string[],
        },
        {
          id: 'draconic-conclave',
          name: 'Draconic Conclave',
          commander: true,
          teamLife: 40,
          text: 'Commander duo.',
          enemies: ['Dragon Sovereign', 'Boros Forgemaster'],
        },
      ],
    } as never);
  });

  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
  });

  it('renders enemy names from objects and strings without [object Object]', async () => {
    renderThg();
    expect(await screen.findByText('Opposing pair: Gruul Brawler & Dimir Schemer')).toBeTruthy();
    expect(screen.queryByText(/\[object Object\]/)).toBeNull();

    // Opening Versus keeps the formatted enemy names as the tagline.
    fireEvent.click(screen.getByRole('button', { name: /Start 2HG Match/i }));
    expect(await screen.findByText('Gruul Brawler & Dimir Schemer')).toBeTruthy();
  });

  it('marks the selected AI partner clearly and updates on click', async () => {
    renderThg();
    const boros = await screen.findByRole('radio', { name: /Boros Vanguard/i });
    const azorius = screen.getByRole('radio', { name: /Azorius Tactician/i });
    expect(boros.getAttribute('aria-checked')).toBe('true');
    expect(azorius.getAttribute('aria-checked')).toBe('false');
    expect(boros.querySelector('[aria-label="Selected"]')).not.toBeNull();

    fireEvent.click(azorius);
    expect(boros.getAttribute('aria-checked')).toBe('false');
    expect(azorius.getAttribute('aria-checked')).toBe('true');
    expect(azorius.querySelector('[aria-label="Selected"]')).not.toBeNull();
    expect(boros.querySelector('[aria-label="Selected"]')).toBeNull();
  });

  it('distinguishes Constructed vs Commander deck selection and notes filtered decks', async () => {
    renderThg();
    expect(await screen.findByLabelText(/Your Constructed deck/i)).toBeTruthy();
    expect(screen.getByRole('option', { name: 'Burn Deck (Modern)' })).toBeTruthy();
    expect(screen.queryByRole('option', { name: /Atraxa Brew/ })).toBeNull();
    expect(screen.getByText('Constructed 2HG only (1 hidden).')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: /Draconic Conclave/i }));
    await waitFor(() => {
      expect(screen.getByLabelText(/Your Commander deck/i)).toBeTruthy();
    });
    expect(screen.getByRole('option', { name: 'Atraxa Brew (Commander)' })).toBeTruthy();
    expect(screen.queryByRole('option', { name: /Burn Deck/ })).toBeNull();
    expect(screen.getByText('Commander 2HG only (1 hidden).')).toBeTruthy();
  });
});
