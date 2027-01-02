// @vitest-environment happy-dom
import { QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { beforeEach, describe, expect, test, vi } from 'vitest';
import { api } from '../connection';
import { queryClient } from '../queries';
import { useDecks } from '../stores/decks';
import { useSession } from '../stores/session';
import { CareerArchenemyScreen } from '../career/CareerArchenemyScreen';
import { CareerChallengeScreen } from '../career/CareerChallengeScreen';
import { ChallengesScreen } from './ChallengesScreen';

describe('ChallengesScreen and free-deck Weekly Challenge', () => {
  beforeEach(() => {
    queryClient.clear();
    useSession.setState({ phase: 'signedIn', userName: 'tester', connection: 'open' });
    useDecks.setState({
      loaded: true,
      saved: [
        {
          id: 'free-1',
          name: 'Freeform Goblins',
          format: 'Freeform',
          cardCount: 60,
          colors: ['R'],
          updatedAt: 1,
        } as never,
      ],
    });
    vi.spyOn(api, 'careerState').mockResolvedValue({
      enabled: true,
      profile: { coins: 0, xp: 0, level: 1, collection: false },
    });
    vi.spyOn(api, 'careerHordes').mockResolvedValue([
      { id: 'shamblers', name: 'Shamblers', beaten: false },
    ]);
    vi.spyOn(api, 'careerArchenemy').mockResolvedValue({
      encounters: [{ id: 'nicol-bolas', name: 'Nicol Bolas', beaten: false }],
      schemes: [],
    });
    vi.spyOn(api, 'careerThg').mockResolvedValue({
      pairs: [{ id: 'guild-clash', name: 'Guild Clash', beaten: false }],
      partners: [],
    });
    vi.spyOn(api, 'careerChallenge').mockResolvedValue({
      week: '2026-W53',
      name: 'Warden Trial',
      text: 'Defeat the warden.',
      opponentName: 'Trial Warden',
      skill: 5,
      rule: 'turns',
      attempts: 0,
      won: false,
      board: [],
    });
    vi.spyOn(api, 'careerPuzzles').mockResolvedValue([
      { id: 'p1', number: 1, name: 'Lethal Line', open: true, solved: false },
    ]);
    vi.spyOn(api, 'metaLibrary').mockResolvedValue([
      {
        id: 'modern',
        name: 'Modern',
        decks: [{ file: 'modern/burn.dck', name: 'Modern Burn', deckType: 'Constructed - Modern', colors: 'R' }],
      },
    ]);
  });

  test('renders standalone Challenges hub without requiring a Career collection', async () => {
    render(
      <QueryClientProvider client={queryClient}>
        <MemoryRouter initialEntries={['/challenges']}>
          <ChallengesScreen />
        </MemoryRouter>
      </QueryClientProvider>,
    );

    expect(await screen.findByText('Solo Challenges')).toBeTruthy();
    expect(screen.getByRole('link', { name: /Hordes/i }).getAttribute('href')).toBe('/challenges/hordes');
    expect(screen.getByRole('link', { name: /Archenemy/i }).getAttribute('href')).toBe('/challenges/archenemy');
    expect(screen.getByRole('link', { name: /Two-Headed Giant/i }).getAttribute('href')).toBe('/challenges/thg');
    expect(screen.getByRole('link', { name: /Weekly Challenge/i }).getAttribute('href')).toBe('/challenges/challenge');
    expect(screen.getByRole('link', { name: /Puzzles/i }).getAttribute('href')).toBe('/challenges/puzzles');
  });

  test('allows selecting a free meta deck on Weekly Challenge without Career collection', async () => {
    const challengePlay = vi.spyOn(api, 'careerChallengePlay').mockResolvedValue({
      tableId: 't1',
      opponentId: 'challenge:2026-W53',
    });

    render(
      <QueryClientProvider client={queryClient}>
        <MemoryRouter initialEntries={['/challenges/challenge']}>
          <CareerChallengeScreen />
        </MemoryRouter>
      </QueryClientProvider>,
    );

    expect(await screen.findByText('Warden Trial')).toBeTruthy();
    await screen.findByRole('option', { name: 'Modern Burn' });
    const select = await screen.findByLabelText('Your deck');
    fireEvent.change(select, { target: { value: 'meta:modern/burn.dck' } });
    expect(screen.getByText(/Free deck mode: unranked/i)).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: /Play the challenge/i }));
    const fightBtn = await screen.findByRole('button', { name: /Fight/i });
    fireEvent.click(fightBtn);

    expect(challengePlay).toHaveBeenCalledWith('modern/burn.dck', null);
  });

  test('renders fallback table seats on Archenemy screen when opponents list is empty (#714)', async () => {
    vi.spyOn(api, 'careerArchenemy').mockResolvedValue({
      encounters: [
        {
          id: 'nicol-bolas',
          name: 'Nicol Bolas',
          mode: 'hunt',
          text: 'Face the dragon god.',
          opponents: [],
          archenemyLife: 60,
          challengerLife: 20,
          beaten: false,
        },
        {
          id: 'become-boss',
          name: 'Become the Archenemy',
          mode: 'become',
          text: 'Take on three challengers.',
          opponents: [],
          archenemyLife: 60,
          challengerLife: 20,
          beaten: false,
        },
      ],
      schemes: [],
    });

    render(
      <QueryClientProvider client={queryClient}>
        <MemoryRouter initialEntries={['/challenges/archenemy']}>
          <CareerArchenemyScreen />
        </MemoryRouter>
      </QueryClientProvider>,
    );

    expect(await screen.findByText('Table seats: You + 2 AI allies vs Nicol Bolas')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: /Become the Archenemy/i }));
    expect(await screen.findByText('Table seats: You (Archenemy) vs 3 AI challengers')).toBeTruthy();
  });
});
