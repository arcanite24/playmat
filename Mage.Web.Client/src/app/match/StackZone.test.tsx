import { render } from '@testing-library/react';
import { expect, it } from 'vitest';
import type { CardView } from '../../protocol/generated/views';
import { StackZone } from './StackZone';
import styles from './StackZone.module.css';

const bolt = { id: 'bolt', cardId: 'bolt-card', name: 'Lightning Bolt' } as CardView;

function zone(clickable: string[], aside: { top: number; width: number } | null) {
  const { container } = render(
    <StackZone items={[bolt]} clickable={new Set(clickable)} selected={new Set()} sleeveOf={() => 'default'} onClick={() => undefined} originOf={() => undefined} aside={aside} />,
  );
  return container.querySelector('section')!;
}

it('makes room while you choose targets on the table', () => {
  const room = { top: 700, width: 145 };
  const aside = zone(['bear'], room);
  expect(aside.classList.contains(styles.aside!)).toBe(true);
  expect(aside.style.getPropertyValue('--aside-top')).toBe('700px');
  expect(aside.style.getPropertyValue('--aside-width')).toBe('145px');
  expect(zone(['bear'], null).classList.contains(styles.aside!)).toBe(false);
});

it('stays where it is when a spell on it can be chosen', () => {
  expect(zone(['bolt'], { top: 700, width: 145 }).classList.contains(styles.aside!)).toBe(false);
});
