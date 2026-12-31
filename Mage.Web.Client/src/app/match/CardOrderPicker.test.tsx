import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { act, fireEvent, render, renderHook, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { detectCardOrderPrompt } from '../../core/game/cardOrder';
import type { GameSession, GameSessionState } from '../../core/game/gameSession';
import { parsePrompt } from '../../core/game/prompt';
import type { CardView, GameClientMessage } from '../../protocol/generated/views';
import { CardOrderPicker } from './CardOrderPicker';
import { useBatchOrder } from './useBatchOrder';

const card = (id: string, name: string, manaValue: number, cardTypes: CardView['cardTypes']): CardView => ({
  id,
  name,
  manaValue,
  cardTypes,
  expansionSetCode: 'M10',
  cardNumber: '1',
});

function makeOrderPrompt(targets: string[], message = 'Select card ORDER to put on the TOP of your library (last one chosen will be topmost)') {
  return parsePrompt('GAME_TARGET', {
    message,
    flag: true,
    targets,
    min: 0,
    max: 0,
    options: { queryType: 'PICK_TARGET' },
  } as unknown as GameClientMessage);
}

describe('CardOrderPicker', () => {
  const forest = card('c1', 'Forest', 0, ['LAND']);
  const dragon = card('c2', 'Dragon', 6, ['CREATURE']);
  const bolt = card('c3', 'Lightning Bolt', 1, ['INSTANT']);
  const cards = [forest, dragon, bolt];
  const prompt = makeOrderPrompt(['c1', 'c2', 'c3']);
  const spec = detectCardOrderPrompt(prompt, cards)!;

  it('renders position badges, direction anchors, and applies shortcut toolbar sorts', () => {
    const onConfirm = vi.fn();
    render(
      <CardOrderPicker
        spec={spec}
        cards={cards}
        sleeve="default"
        headline={prompt.text}
        onConfirm={onConfirm}
      />,
    );

    const dialog = screen.getByRole('dialog', { name: 'Order top of library' });
    expect(within(dialog).getByText('#1 · Top')).toBeTruthy();
    expect(within(dialog).getByText('#3 · Deepest')).toBeTruthy();
    expect((within(dialog).getByRole('button', { name: 'Reset' }) as HTMLButtonElement).disabled).toBe(true);

    // Reverse -> [bolt, dragon, forest]
    fireEvent.click(within(dialog).getByRole('button', { name: 'Reverse' }));
    expect(within(dialog).getAllByRole('listitem').map((li) => li.getAttribute('data-card-id'))).toEqual(['c3', 'c2', 'c1']);

    // High to low mana -> [dragon, bolt, forest]
    fireEvent.click(within(dialog).getByRole('button', { name: 'High to low mana' }));
    expect(within(dialog).getAllByRole('listitem').map((li) => li.getAttribute('data-card-id'))).toEqual(['c2', 'c3', 'c1']);

    // Low to high mana -> [forest, bolt, dragon]
    fireEvent.click(within(dialog).getByRole('button', { name: 'Low to high mana' }));
    expect(within(dialog).getAllByRole('listitem').map((li) => li.getAttribute('data-card-id'))).toEqual(['c1', 'c3', 'c2']);

    // Lands last -> [bolt, dragon, forest]
    fireEvent.click(within(dialog).getByRole('button', { name: 'Lands last' }));
    expect(within(dialog).getAllByRole('listitem').map((li) => li.getAttribute('data-card-id'))).toEqual(['c3', 'c2', 'c1']);

    // Reset -> [forest, dragon, bolt]
    fireEvent.click(within(dialog).getByRole('button', { name: 'Reset' }));
    expect(within(dialog).getAllByRole('listitem').map((li) => li.getAttribute('data-card-id'))).toEqual(['c1', 'c2', 'c3']);
  });

  it('supports per-card quick move controls with disabled boundaries', () => {
    const onConfirm = vi.fn();
    render(
      <CardOrderPicker
        spec={spec}
        cards={cards}
        sleeve="default"
        headline={prompt.text}
        onConfirm={onConfirm}
      />,
    );

    expect((screen.getByRole('button', { name: 'Move Forest left' }) as HTMLButtonElement).disabled).toBe(true);
    expect((screen.getByRole('button', { name: 'Move Lightning Bolt right' }) as HTMLButtonElement).disabled).toBe(true);

    fireEvent.click(screen.getByRole('button', { name: 'Move Lightning Bolt to first' }));
    expect(screen.getAllByRole('listitem').map((li) => li.getAttribute('data-card-id'))).toEqual(['c3', 'c1', 'c2']);

    fireEvent.click(screen.getByRole('button', { name: 'Move Forest right' }));
    expect(screen.getAllByRole('listitem').map((li) => li.getAttribute('data-card-id'))).toEqual(['c3', 'c2', 'c1']);

    fireEvent.click(screen.getByRole('button', { name: 'Confirm order' }));
    expect(onConfirm.mock.calls[0][0].map((c: CardView) => c.id)).toEqual(['c3', 'c2', 'c1']);
  });

  it('supports keyboard grab-move-drop and Escape cancel', () => {
    const onConfirm = vi.fn();
    render(
      <CardOrderPicker
        spec={spec}
        cards={cards}
        sleeve="default"
        headline={prompt.text}
        onConfirm={onConfirm}
      />,
    );

    const forestHandle = screen.getByRole('button', { name: /Forest, position 1 of 3/ });
    fireEvent.keyDown(forestHandle, { key: ' ' });
    expect(forestHandle.getAttribute('aria-pressed')).toBe('true');

    fireEvent.keyDown(forestHandle, { key: 'ArrowRight' });
    expect(screen.getAllByRole('listitem').map((li) => li.getAttribute('data-card-id'))).toEqual(['c2', 'c1', 'c3']);

    // Cancel with Escape restores pre-grab order
    fireEvent.keyDown(forestHandle, { key: 'Escape' });
    expect(forestHandle.getAttribute('aria-pressed')).toBe('false');
    expect(screen.getAllByRole('listitem').map((li) => li.getAttribute('data-card-id'))).toEqual(['c1', 'c2', 'c3']);

    // Move again and drop with Space
    fireEvent.keyDown(forestHandle, { key: ' ' });
    fireEvent.keyDown(forestHandle, { key: 'End' });
    fireEvent.keyDown(forestHandle, { key: ' ' });
    expect(screen.getAllByRole('listitem').map((li) => li.getAttribute('data-card-id'))).toEqual(['c2', 'c3', 'c1']);
  });

  it('preserves order while peeking at the board', () => {
    render(
      <CardOrderPicker
        spec={spec}
        cards={cards}
        sleeve="default"
        headline={prompt.text}
        onConfirm={vi.fn()}
      />,
    );

    fireEvent.click(screen.getByRole('button', { name: 'Reverse' }));
    fireEvent.click(screen.getByRole('button', { name: 'See the board' }));
    expect(screen.queryByRole('dialog')).toBeNull();

    fireEvent.click(screen.getByRole('button', { name: 'Back to choice' }));
    expect(screen.getAllByRole('listitem').map((li) => li.getAttribute('data-card-id'))).toEqual(['c3', 'c2', 'c1']);
  });

  it('bounds grid tracks and horizontal rail width when many triggers are queued', () => {
    const many = Array.from({ length: 24 }, (_, i) => card(`t${i}`, `Trigger ${i + 1}`, 0, ['ENCHANTMENT']));
    const triggerPrompt = parsePrompt('GAME_TARGET', {
      message: 'Pick triggered ability (goes to the stack first)',
      flag: true,
      targets: many.map((c) => c.id!),
      cardsView1: Object.fromEntries(many.map((c) => [c.id!, c])),
      min: 0,
      max: 0,
      options: { queryType: 'PICK_ABILITY' },
    } as unknown as GameClientMessage);
    const triggerSpec = detectCardOrderPrompt(triggerPrompt, many);
    expect(triggerSpec).not.toBeNull();

    render(
      <CardOrderPicker
        spec={triggerSpec!}
        cards={many}
        sleeve="default"
        headline={triggerPrompt.text}
        onConfirm={vi.fn()}
      />,
    );

    expect(screen.getAllByRole('listitem')).toHaveLength(24);
    const css = readFileSync(resolve(__dirname, 'CardOrderPicker.module.css'), 'utf8');
    expect(css).toMatch(/\.scrim\s*\{[^}]*grid-template-columns:\s*minmax\(0,\s*1fr\)/s);
    expect(css).toMatch(/\.scrim\s*\{[^}]*grid-template-rows:\s*minmax\(0,\s*1fr\)/s);
    expect(css).toMatch(/\.panel\s*\{[^}]*min-width:\s*0/s);
    expect(css).toMatch(/\.rail\s*\{[^}]*min-width:\s*0/s);
  });
});

describe('useBatchOrder', () => {
  it('drains a 3-card libraryTop sequence automatically from a single confirmation', async () => {
    const respond = vi.fn().mockResolvedValue(undefined);
    const session = { respond } as unknown as GameSession;

    const c1 = card('c1', 'Forest', 0, ['LAND']);
    const c2 = card('c2', 'Dragon', 6, ['CREATURE']);
    const c3 = card('c3', 'Lightning Bolt', 1, ['INSTANT']);

    const makeState = (p: ReturnType<typeof parsePrompt> | null, awaitingServer = false): GameSessionState => ({
      prompt: p,
      awaitingServer,
    } as GameSessionState);

    const p1 = makeOrderPrompt(['c1', 'c2', 'c3']);
    const p2 = makeOrderPrompt(['c1', 'c2']);

    const { result, rerender } = renderHook(
      ({ state, cards }: { state: GameSessionState; cards: CardView[] | null }) => useBatchOrder(session, state, cards, true),
      { initialProps: { state: makeState(p1), cards: [c1, c2, c3] } },
    );

    expect(result.current.spec?.kind).toBe('libraryTop');
    // User wants [c3, c2, c1] (c3 topmost, c1 deepest) -> sends c1 first, then c2
    act(() => result.current.submit([c3, c2, c1]));
    expect(respond).toHaveBeenCalledTimes(1);
    expect(respond).toHaveBeenLastCalledWith({ type: 'uuid', id: 'c1' });
    expect(result.current.draining).toBe(true);

    // Server still waiting on step 1 -> does not dispatch twice
    rerender({ state: makeState(p2, true), cards: [c1, c2] });
    expect(respond).toHaveBeenCalledTimes(1);

    // Server sends second prompt with remaining [c2, c3]
    const p2Real = makeOrderPrompt(['c2', 'c3']);
    await act(async () => {
      rerender({ state: makeState(p2Real, false), cards: [c2, c3] });
      await Promise.resolve();
    });
    expect(respond).toHaveBeenCalledTimes(2);
    expect(respond).toHaveBeenLastCalledWith({ type: 'uuid', id: 'c2' });
    expect(result.current.draining).toBe(false);
  });
});
