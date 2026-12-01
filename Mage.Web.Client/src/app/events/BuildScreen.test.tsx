// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import type { CardView } from '../../protocol/generated/views';
import { useCardInfoStore } from '../decks/cardInfo';
import { useEvents } from '../stores/events';
import { BuildScreen } from './BuildScreen';

vi.mock('../connection', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../connection')>();
  return {
    ...actual,
    api: {
      ...actual.api,
      deckSave: vi.fn().mockResolvedValue(true),
      searchCards: vi.fn().mockResolvedValue([]),
    },
  };
});

beforeEach(() => {
  useCardInfoStore.setState({
    info: new Map<string, CardView>([
      ['M21:150', {
        name: 'Shock',
        expansionSetCode: 'M21',
        cardNumber: '150',
        cardTypes: ['INSTANT'],
        rules: ['Shock deals 2 damage to any target.'],
        manaValue: 1,
      } as CardView],
    ]),
  });
  useEvents.setState({
    construct: {
      tableId: 't1',
      kind: 'construct',
      limited: true,
      submitted: false,
      deck: {
        cards: {},
        sideboard: {
          c1: { id: 'c1', name: 'Shock', expansionSetCode: 'M21', cardNumber: '150' },
        },
      },
    } as never,
  });
});

afterEach(() => {
  cleanup();
  useEvents.setState({ construct: null });
});

describe('BuildScreen card zoom (#593)', () => {
  function mount() {
    return render(
      <MemoryRouter initialEntries={['/build/t1']}>
        <Routes>
          <Route path="/build/:tableId" element={<BuildScreen />} />
        </Routes>
      </MemoryRouter>,
    );
  }

  test('opens CardInspect from the inspect button and right-click without moving the card', () => {
    mount();
    fireEvent.click(screen.getByRole('button', { name: 'Inspect Shock' }));
    expect(screen.getByRole('dialog')).toBeTruthy();
    expect(screen.getByText('Shock deals 2 damage to any target.')).toBeTruthy();

    fireEvent.keyDown(document.activeElement ?? document.body, { key: 'Escape' });
    // card stayed in the pool
    expect(screen.getByRole('region', { name: 'Card pool, 1 cards' })).toBeTruthy();
    fireEvent.contextMenu(screen.getByRole('button', { name: 'Shock' }));
    expect(screen.getByText('Shock deals 2 damage to any target.')).toBeTruthy();
  });
});
