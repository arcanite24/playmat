import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, test, vi } from 'vitest';
import { MatPrint } from './MatPrint';
import styles from './MatPrint.module.css';

// stand-ins that say which picture the mat would show, forwarding className and onLoad for fit checks
vi.mock('../career/Art', () => ({
  Art: ({ id, className, onLoad }: { id: string; className?: string; onLoad?: (e: unknown) => void }) => (
    <img data-testid="painting" data-id={id} className={className} alt="" onLoad={onLoad as never} />
  ),
}));
vi.mock('../ui/MatPrint', () => ({ MatPrint: ({ card }: { card: { name?: string } | null }) => <div data-testid="print">{card?.name ?? 'none'}</div> }));

const cloth = { id: 'mat-tavern', career: true } as never;
const card = { name: 'The Tabernacle at Pendrell Vale' } as never;

describe('MatPrint', () => {
  test('an equipped Career playmat shows its painting over the deck print', () => {
    render(<MatPrint cloth={cloth} card={card} enabled />);
    expect(screen.getByTestId('painting').getAttribute('data-id')).toBe('mat-tavern');
  });

  test('a card picked for the mat wins over the painting (#146)', () => {
    render(<MatPrint cloth={cloth} card={card} enabled chosenCard />);
    expect(screen.queryByTestId('painting')).toBeNull();
    expect(screen.getByTestId('print').textContent).toBe('The Tabernacle at Pendrell Vale');
  });

  test('with no card picked yet, the painting stays', () => {
    render(<MatPrint cloth={cloth} card={null} enabled chosenCard />);
    expect(screen.getByTestId('painting')).toBeTruthy();
  });

  test('uses emblem fit for square medallions and scene fit for 16:9 paintings', () => {
    const { rerender } = render(<MatPrint cloth={{ id: 'pine', career: true } as never} card={null} enabled />);
    expect(screen.getByTestId('painting').className).toBe(styles.emblem);

    rerender(<MatPrint cloth={{ id: 'rust', career: true } as never} card={null} enabled />);
    expect(screen.getByTestId('painting').className).toBe(styles.emblem);

    rerender(<MatPrint cloth={{ id: 'obsidian-forge', career: true } as never} card={null} enabled />);
    expect(screen.getByTestId('painting').className).toBe(styles.scene);

    rerender(<MatPrint cloth={{ id: 'clockwk-mat', career: true } as never} card={null} enabled />);
    expect(screen.getByTestId('painting').className).toBe(styles.scene);
  });

  test('detects square aspect ratio on image load for unknown playmat ids', () => {
    render(<MatPrint cloth={{ id: 'mystery-mat', career: true } as never} card={null} enabled />);
    const img = screen.getByTestId('painting');
    expect(img.className).toBe(styles.scene);

    Object.defineProperty(img, 'naturalWidth', { value: 640, configurable: true });
    Object.defineProperty(img, 'naturalHeight', { value: 640, configurable: true });
    fireEvent.load(img);
    expect(img.className).toBe(styles.emblem);
  });
});
