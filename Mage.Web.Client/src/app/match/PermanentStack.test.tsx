import { act, fireEvent, render } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import type { PermanentView } from '../../protocol/generated/views';
import { PermanentStack } from './PermanentStack';
import { fitRow, type PermanentGroup } from './boardModel';
import { useMatchUi } from './matchUi';

it.each([0, 1, 6, 12])('keeps the host close to %i attachments and within its row', (count) => {
  const host: PermanentView = { id: 'host', name: 'Kor Spiritdancer', cardTypes: ['CREATURE'] };
  const attachments = Array.from({ length: count }, (_, i): PermanentView => ({ id: `aura${i}`, name: `Aura ${i}`, cardTypes: ['ENCHANTMENT'] }));
  const group: PermanentGroup = { key: 'host', lead: host, members: [host], attachments };
  const fit = fitRow([group], 1126, 202, 150, 58);
  const onClick = vi.fn();
  const { container } = render(<PermanentStack group={group} width={fit.cardWidth} sleeve="default" clickable={new Set(attachments.map((card) => card.id!))} selected={new Set()} attacking={new Set()} blocking={new Set()} forward={1} onClick={onClick} />);
  const slot = container.firstElementChild as HTMLElement;
  const card = container.querySelector<HTMLElement>('[data-object-id="host"]')!;
  expect(parseFloat(card.style.top)).toBeCloseTo(count > 0 ? fit.cardWidth * 0.18 : 0);
  expect(parseFloat(slot.style.height)).toBeLessThanOrEqual(202.5);
  expect(parseFloat(card.style.top) + parseFloat(card.style.height)).toBeCloseTo(parseFloat(slot.style.height));
  for (const attachment of attachments) {
    const aura = container.querySelector<HTMLElement>(`[data-object-id="${attachment.id}"]`)!;
    expect(aura.style.top).toBe('0px');
    fireEvent.click(aura);
    expect(onClick).toHaveBeenLastCalledWith(attachment.id);
  }
});

it('marks the permanent a hovered stack ability or an open question comes from (#227)', () => {
  const hydra = (id: string): PermanentView => ({ id, name: 'Guiding Hydra', cardTypes: ['CREATURE'] });
  const groups: PermanentGroup[] = ['hydra-1', 'hydra-2'].map((id) => ({ key: id, lead: hydra(id), members: [hydra(id)], attachments: [] }));
  const { container } = render(<>{groups.map((group) => <PermanentStack key={group.key} group={group} width={120} sleeve="default" clickable={new Set()} selected={new Set()} attacking={new Set()} blocking={new Set()} forward={1} onClick={() => undefined} />)}</>);
  const marked = () => [...container.querySelectorAll('[data-object-id]')].filter((card) => card.getAttribute('aria-label')?.includes('source of the ability')).map((card) => card.getAttribute('data-object-id'));
  expect(marked()).toEqual([]);
  act(() => useMatchUi.setState({ promptSource: 'hydra-2' }));
  expect(marked()).toEqual(['hydra-2']);
  // hovering the other one's ability on the stack marks that one instead
  act(() => useMatchUi.getState().setSourceHover('hydra-1'));
  expect(marked()).toEqual(['hydra-1']);
  act(() => useMatchUi.setState({ sourceHover: null, promptSource: null }));
  expect(marked()).toEqual([]);
});

it('drops the block line when its card leaves mid-drag or loses the pointer', () => {
  const proto = HTMLElement.prototype as unknown as Record<string, unknown>;
  proto.setPointerCapture ??= () => undefined;
  proto.hasPointerCapture ??= () => false;
  proto.releasePointerCapture ??= () => undefined;
  const doc = document as unknown as Record<string, unknown>;
  doc.elementsFromPoint ??= () => [];
  const bear: PermanentView = { id: 'bear', name: 'Grizzly Bears', cardTypes: ['CREATURE'] };
  const group: PermanentGroup = { key: 'bear', lead: bear, members: [bear], attachments: [] };
  const stack = () => <PermanentStack group={group} width={120} sleeve="default" clickable={new Set(['bear'])} selected={new Set()} attacking={new Set()} blocking={new Set()} forward={1} onClick={() => undefined} onBlockDrop={() => true} />;
  const drag = (card: HTMLElement) => {
    fireEvent.pointerDown(card, { button: 0, pointerId: 1, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(card, { pointerId: 1, clientX: 200, clientY: 200 });
  };

  const first = render(stack());
  drag(first.container.querySelector<HTMLElement>('[data-object-id="bear"]')!);
  expect(useMatchUi.getState().blockDrag?.blockerId).toBe('bear');
  first.unmount();
  expect(useMatchUi.getState().blockDrag).toBeNull();

  const second = render(stack());
  const card = second.container.querySelector<HTMLElement>('[data-object-id="bear"]')!;
  drag(card);
  expect(useMatchUi.getState().blockDrag).not.toBeNull();
  act(() => {
    card.dispatchEvent(new Event('lostpointercapture', { bubbles: true }));
  });
  expect(useMatchUi.getState().blockDrag).toBeNull();
  second.unmount();
});

it('renders Arena-style computed P/T plaques without a minus-damage suffix', () => {
  const damaged: PermanentView = {
    id: 'courser',
    name: 'Centaur Courser',
    cardTypes: ['CREATURE'],
    power: '3',
    toughness: '3',
    damage: 1,
    original: { power: '3', toughness: '3' },
  };
  const buffedDamaged: PermanentView = {
    id: 'buffed',
    name: 'Centaur Courser',
    cardTypes: ['CREATURE'],
    power: '5',
    toughness: '5',
    damage: 1,
    original: { power: '3', toughness: '3' },
  };
  const debuffed: PermanentView = {
    id: 'bear',
    name: 'Grizzly Bears',
    cardTypes: ['CREATURE'],
    power: '1',
    toughness: '1',
    originalPower: { cardValue: '2', baseValue: 2 },
    originalToughness: { cardValue: '2', baseValue: 2 },
  };
  const makeGroup = (p: PermanentView): PermanentGroup => ({ key: p.id!, lead: p, members: [p], attachments: [] });
  const { container } = render(
    <>
      {[damaged, buffedDamaged, debuffed].map((perm) => (
        <PermanentStack
          key={perm.id}
          group={makeGroup(perm)}
          width={120}
          sleeve="default"
          clickable={new Set()}
          selected={new Set()}
          attacking={new Set()}
          blocking={new Set()}
          forward={1}
          onClick={() => undefined}
        />
      ))}
    </>,
  );
  const plaques = [...container.querySelectorAll<HTMLElement>('[data-pt-plaque]')];
  expect(plaques.map((el) => el.textContent)).toEqual(['3/2', '5/4', '1/1']);
  expect(plaques[0].getAttribute('title')).toBe('Printed 3/3, 1 damage');
  expect(plaques[1].getAttribute('title')).toBe('Printed 3/3, 1 damage');
  expect(plaques[2].getAttribute('title')).toBe('Printed 2/2');
  expect(container.textContent).not.toContain('−1');

  const cards = [...container.querySelectorAll<HTMLElement>('[data-object-id]')];
  expect(cards[0].getAttribute('aria-label')).toContain('3/2 (printed 3/3, 1 damage)');
});

it('draws a pile as one stack with a number, the next one to pick on top, and keeps a place for every card', () => {
  const members = Array.from({ length: 30 }, (_, i): PermanentView => ({ id: `e${i}`, name: 'Elemental', cardTypes: ['CREATURE'], isToken: true }));
  const group: PermanentGroup = { key: 'pile', lead: members[0], members, attachments: [] };
  const onClick = vi.fn();
  const { container } = render(<PermanentStack group={group} width={80} sleeve="default" clickable={new Set(members.map((card) => card.id!))} selected={new Set(['e0'])} attacking={new Set()} blocking={new Set()} forward={1} onClick={onClick} />);
  expect(container.querySelectorAll('[role="button"]')).toHaveLength(4);
  expect(container.querySelectorAll('[data-object-id]')).toHaveLength(30);
  // the chosen one is among them, to let go of
  expect(container.querySelectorAll('[aria-pressed="true"][data-object-id="e0"]')).toHaveLength(1);
  expect(container.textContent).toContain('×30');
  const cards = [...container.querySelectorAll<HTMLElement>('[role="button"]')];
  fireEvent.click(cards.sort((a, b) => Number(b.style.zIndex) - Number(a.style.zIndex))[0]);
  expect(onClick).toHaveBeenCalledWith('e1');
});

it('moves the keyboard\'s focus on to a pile\'s next card, and says how many there are', () => {
  const members = Array.from({ length: 30 }, (_, i): PermanentView => ({ id: `e${i}`, name: 'Elemental', cardTypes: ['CREATURE'], isToken: true }));
  const pile = (from: number, selected: string[] = []) => {
    const left = members.slice(from);
    return <PermanentStack group={{ key: 'pile', lead: left[0], members: left, attachments: [] }} width={80} sleeve="default" clickable={new Set(left.map((card) => card.id!))} selected={new Set(selected)} attacking={new Set()} blocking={new Set()} forward={1} onClick={vi.fn()} />;
  };
  const { container, rerender } = render(pile(0));
  const card = (id: string) => container.querySelector<HTMLElement>(`[data-object-id="${id}"]`)!;
  expect(card('e0').getAttribute('aria-label')).toContain('one of 30');
  card('e0').focus();
  rerender(pile(1));
  expect(document.activeElement).toBe(card('e1'));
  // not once the player has left it
  card('e1').blur();
  rerender(pile(2));
  expect(document.activeElement).toBe(document.body);
});
