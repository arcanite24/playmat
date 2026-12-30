import { act, fireEvent, render, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { CardFace as Face, CardImageRef, ImageSize } from '../../core/images/imageLinks';
import { CardFace } from './CardFace';
import { CardOverlayBadges } from '../match/CardOverlayBadges';
import { markDecoded } from './imageCache';

const urlFor = (card: CardImageRef, _face: Face, size: ImageSize) => `https://cards.scryfall.io/${size}/front/a/b/${(card.name ?? 'card').toLowerCase()}.jpg?1`;

vi.mock('../../core/images/useCardImage', () => ({
  useCardImage: (card: CardImageRef | null | undefined, face: Face = 'front', size: ImageSize = 'normal') => (card ? urlFor(card, face, size) : undefined),
  imageResolver: () => ({ resolveIfCached: urlFor }),
}));

describe('card picture that fails to load', () => {
  afterEach(() => vi.useRealTimers());

  it('tries again after a wait instead of staying blank', () => {
    vi.useFakeTimers();
    const { container } = render(<CardFace card={{ name: 'Island', expansionSetCode: 'M21', cardNumber: '264' }} />);
    const expected = urlFor({ name: 'Island' }, 'front', 'normal');
    const first = container.querySelector('img');
    expect(first?.getAttribute('src')).toBe(expected);
    expect(first?.getAttribute('loading')).toBe('eager');

    fireEvent.error(first!);
    expect(container.querySelector('img')).toBeNull();
    expect(container.textContent).toContain('Island');

    act(() => vi.advanceTimersByTime(2_000));
    const second = container.querySelector('img');
    expect(second?.getAttribute('src')).toBe(expected);
    expect(second).not.toBe(first);
  });

  it('gives up after the last retry and keeps the text frame', () => {
    vi.useFakeTimers();
    const { container } = render(<CardFace card={{ name: 'Swamp', expansionSetCode: 'M21', cardNumber: '266' }} />);
    for (let attempt = 0; attempt < 6; attempt++) {
      fireEvent.error(container.querySelector('img')!);
      act(() => vi.advanceTimersByTime(300_000));
    }
    fireEvent.error(container.querySelector('img')!);
    act(() => vi.advanceTimersByTime(600_000));
    expect(container.querySelector('img')).toBeNull();
    expect(container.textContent).toContain('Swamp');
  });
});

describe('zero-flash card picture fallbacks and priorities', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('uses an already-decoded normal picture immediately for small cards without re-fetching', () => {
    const bolt = { name: 'Bolt', expansionSetCode: 'M10', cardNumber: '146' };
    const normalUrl = urlFor(bolt, 'front', 'normal');
    markDecoded(normalUrl);

    const { container } = render(<CardFace card={bolt} size="small" />);
    const img = container.querySelector('img');
    expect(img?.getAttribute('src')).toBe(normalUrl);
    expect(container.firstElementChild?.hasAttribute('data-loaded')).toBe(true);
  });

  it('shows already-decoded normal picture on frame 0 while upgrading to large off-main-thread', async () => {
    const forest = { name: 'Forest', expansionSetCode: 'M21', cardNumber: '274' };
    const normalUrl = urlFor(forest, 'front', 'normal');
    const largeUrl = urlFor(forest, 'front', 'large');
    markDecoded(normalUrl);

    let finishDecode!: () => void;
    vi.stubGlobal('Image', class {
      decoding = '';
      src = '';
      complete = false;
      naturalWidth = 0;
      decode() {
        return new Promise<void>((resolve) => {
          finishDecode = () => {
            this.complete = true;
            this.naturalWidth = 672;
            resolve();
          };
        });
      }
    });

    const { container } = render(<CardFace card={forest} size="large" priority="high" />);
    // Frame 0: immediately shows the already-decoded normal picture at opacity 1 (data-loaded)
    expect(container.querySelector('img')?.getAttribute('src')).toBe(normalUrl);
    expect(container.firstElementChild?.hasAttribute('data-loaded')).toBe(true);

    // Once large finishes off-main-thread decode, it swaps cleanly to large without ever losing data-loaded
    act(() => finishDecode());
    await waitFor(() => expect(container.querySelector('img')?.getAttribute('src')).toBe(largeUrl));
    expect(container.firstElementChild?.hasAttribute('data-loaded')).toBe(true);
  });

  it('applies lazy loading only when priority="lazy" and high fetch priority when priority="high"', () => {
    const plains = { name: 'Plains', expansionSetCode: 'M21', cardNumber: '260' };
    const { container, rerender } = render(<CardFace card={plains} priority="lazy" />);
    expect(container.querySelector('img')?.getAttribute('loading')).toBe('lazy');

    rerender(<CardFace card={plains} priority="high" />);
    const img = container.querySelector('img');
    expect(img?.getAttribute('loading')).toBe('eager');
    expect(img?.getAttribute('fetchpriority')).toBe('high');
  });

  it('renders modified mana cost and stat overlay badges via overlay slot', () => {
    const bolt = { name: 'Bolt', expansionSetCode: 'M10', cardNumber: '146', manaCostLeftStr: ['{3}', '{R}'] };
    const { container } = render(
      <CardFace
        card={bolt}
        overlay={(
          <CardOverlayBadges
            cost={{ symbols: ['{2}', '{R}'], baseSymbols: ['{3}', '{R}'], change: 'reduced' }}
            stats={{ power: '5', toughness: '4', powerTone: 'up', toughnessTone: 'down', damaged: true }}
          />
        )}
      />,
    );
    const badge = container.querySelector('[data-modified-cost="reduced"]');
    expect(badge).not.toBeNull();
    expect(badge?.getAttribute('data-cost')).toBe('reduced');
    expect(badge?.querySelector('.ms-2')).not.toBeNull();
    expect(badge?.querySelector('.ms-r')).not.toBeNull();

    const statBadge = container.querySelector('[data-tone="down"]');
    expect(statBadge?.textContent).toBe('5/4');
  });
});
