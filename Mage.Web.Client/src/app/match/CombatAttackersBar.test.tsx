// @vitest-environment happy-dom
import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, test, vi } from 'vitest';
import type { Interaction } from '../../core/game/interaction';
import type { GameView } from '../../protocol/generated/views';
import { CombatAttackersBar } from './CombatAttackersBar';

const fourPlayerView: GameView = {
  myPlayerId: 'me',
  turn: 6,
  players: [
    { playerId: 'me', name: 'You' },
    { playerId: 'p2', name: 'Alice' },
    { playerId: 'p3', name: 'Bob' },
    { playerId: 'p4', name: 'Carol' },
  ],
  combat: [
    {
      defenderId: 'me',
      defenderName: 'You',
      attackers: {
        a1: {
          id: 'a1',
          name: 'Serra Angel',
          power: '4',
          toughness: '4',
          cardTypes: ['CREATURE'],
          rules: ['Flying, vigilance'],
        },
        a2: {
          id: 'a2',
          name: 'Goblin Warlord',
          power: '3',
          toughness: '2',
          cardTypes: ['CREATURE'],
          rules: ['Menace'],
        },
      },
      blockers: {
        b1: { id: 'b1', name: 'Grizzly Bears' },
      },
    },
    {
      defenderId: 'p3',
      defenderName: 'Bob',
      attackers: {
        a3: {
          id: 'a3',
          name: 'Hill Giant',
          power: '3',
          toughness: '3',
          cardTypes: ['CREATURE'],
        },
      },
      blockers: {},
    },
  ],
};

describe('CombatAttackersBar', () => {
  test('renders attacking creatures with P/T, keywords, blockers, and large click targets during blocker assignment', () => {
    const onPick = vi.fn();
    const interaction: Interaction = {
      mode: 'target',
      prompt: {
        kind: 'target',
        message: 'Select attacker to block',
        text: 'Select attacker to block',
        options: {},
        targets: ['a1', 'a2'],
        cards: null,
        required: false,
        chosen: [],
        doneLabel: null,
      },
      headline: 'Select attacker to block',
      clickable: new Map([['a1', { type: 'uuid', id: 'a1' }], ['a2', { type: 'uuid', id: 'a2' }]]),
      selected: new Set(),
      mainButton: null,
      secondaryButtons: [],
    };

    render(
      <CombatAttackersBar
        view={fourPlayerView}
        myId="me"
        interaction={interaction}
        clickable={new Set(['a1', 'a2'])}
        blockerName="Llanowar Elves"
        onPick={onPick}
      />,
    );

    expect(screen.getByText('Assign Llanowar Elves to block')).toBeTruthy();
    expect(screen.getAllByText('Serra Angel').length).toBeGreaterThanOrEqual(1);
    expect(screen.getAllByText('4/4').length).toBeGreaterThanOrEqual(1);
    expect(screen.getByText('Flying')).toBeTruthy();
    expect(screen.getByText('Vigilance')).toBeTruthy();
    expect(screen.getAllByText('Goblin Warlord').length).toBeGreaterThanOrEqual(1);
    expect(screen.getByText(/Menace: needs 2nd blocker/i)).toBeTruthy();
    expect(screen.queryByText('Hill Giant')).toBeNull();

    fireEvent.click(screen.getByRole('button', { name: /Serra Angel/i }));
    expect(onPick).toHaveBeenCalledWith('a1');
  });

  test('supports collapse and expand during declareBlockers', () => {
    const interaction: Interaction = {
      mode: 'declareBlockers',
      prompt: { kind: 'declareBlockers', message: 'Declare blockers', text: 'Declare blockers', options: {}, possibleBlockers: ['b1'] },
      headline: 'Declare blockers',
      clickable: new Map(),
      selected: new Set(),
      mainButton: null,
      secondaryButtons: [],
    };

    render(
      <CombatAttackersBar
        view={fourPlayerView}
        myId="me"
        interaction={interaction}
        clickable={new Set(['b1'])}
        onPick={vi.fn()}
      />,
    );

    expect(screen.getByText('Attackers (2)')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: /Collapse attackers strip/i }));
    expect(screen.queryByText('Serra Angel')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: /Expand attackers strip/i }));
    expect(screen.getAllByText('Serra Angel').length).toBeGreaterThanOrEqual(1);
  });

  test('includes attackers targeting planeswalkers you control during declareBlockers', () => {
    const pwView: GameView = {
      ...fourPlayerView,
      players: [
        {
          playerId: 'me',
          name: 'You',
          battlefield: {
            pw1: { id: 'pw1', name: 'Jace, the Mind Sculptor', cardTypes: ['PLANESWALKER'] },
          },
        },
        { playerId: 'p2', name: 'Alice' },
        { playerId: 'p3', name: 'Bob' },
        { playerId: 'p4', name: 'Carol' },
      ],
      combat: [
        ...(fourPlayerView.combat ?? []),
        {
          defenderId: 'pw1',
          defenderName: 'Jace, the Mind Sculptor',
          attackers: {
            a4: { id: 'a4', name: 'Questing Beast', power: '4', toughness: '4', cardTypes: ['CREATURE'] },
          },
          blockers: {},
        },
      ],
    };

    const interaction: Interaction = {
      mode: 'declareBlockers',
      prompt: { kind: 'declareBlockers', message: 'Declare blockers', text: 'Declare blockers', options: {}, possibleBlockers: ['b1'] },
      headline: 'Declare blockers',
      clickable: new Map(),
      selected: new Set(),
      mainButton: null,
      secondaryButtons: [],
    };

    render(
      <CombatAttackersBar
        view={pwView}
        myId="me"
        interaction={interaction}
        clickable={new Set(['b1'])}
        onPick={vi.fn()}
      />,
    );

    expect(screen.getByText('Attackers (3)')).toBeTruthy();
    expect(screen.getAllByText('Questing Beast').length).toBeGreaterThanOrEqual(1);
    expect(screen.getByText('Attacking Jace, the Mind Sculptor')).toBeTruthy();
    expect(screen.queryByText('Hill Giant')).toBeNull();
  });
});
