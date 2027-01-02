// @vitest-environment happy-dom
import { StrictMode } from 'react';
import { render, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { GameView } from '../../protocol/generated/views';
import { useInitialImagesReady, useWarmImages } from './useWarmImages';

const warmCards = vi.fn();
const warmTokenChoices = vi.fn();
const warmImage = vi.fn<(...args: unknown[]) => Promise<void>>(() => Promise.resolve());
const warmCardsReady = vi.fn<(...args: unknown[]) => Promise<void>>(() => Promise.resolve());

let linksLoaded = true;
let linkListener: (() => void) | null = null;
const mockResolver = {
  linksLoaded: () => linksLoaded,
  tokenPicturesInSet: (name: string, set: string) => {
    if (!linksLoaded) return null;
    if (name === 'Food' && set.toUpperCase() === 'ELD') return ['ELD/Food/1', 'ELD/Food/2'];
    return [];
  },
  tokenPictures: (name?: string) => (name === 'Goblin' ? ['M10/Goblin'] : []),
  subscribeKey: (_key: string | null, listener: () => void) => {
    linkListener = listener;
    return () => {
      if (linkListener === listener) linkListener = null;
    };
  },
};

vi.mock('../../core/images/useCardImage', () => ({ imageResolver: () => mockResolver }));
vi.mock('../ui/imageCache', () => ({
  MATCH_SIZES: ['normal', 'large'],
  warmCards: (...args: unknown[]) => warmCards(...args),
  warmTokenChoices: (...args: unknown[]) => warmTokenChoices(...args),
  warmImage: (...args: unknown[]) => warmImage(...args),
  warmCardsReady: (...args: unknown[]) => warmCardsReady(...args),
}));

function Probe({ view }: { view: GameView | null }) {
  const ready = useInitialImagesReady(view, 50);
  return <div data-ready={ready ? 'yes' : 'no'} />;
}

function WarmProbe({ view, options }: { view: GameView | null; options?: Parameters<typeof useWarmImages>[1] }) {
  useWarmImages(view, options);
  return null;
}

describe('useInitialImagesReady', () => {
  beforeEach(() => {
    warmCards.mockClear();
    warmTokenChoices.mockClear();
    warmImage.mockClear();
    warmCardsReady.mockClear();
    linksLoaded = true;
    linkListener = null;
  });

  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it('still resolves to ready under React StrictMode and when subsequent views arrive', async () => {
    vi.stubEnv('MODE', 'development');
    const view1: GameView = { turn: 1, players: [{ playerId: 'me', battlefield: { a: { id: 'a', name: 'Forest' } } }] };
    const view2: GameView = { turn: 1, players: [{ playerId: 'me', battlefield: { a: { id: 'a', name: 'Forest' }, b: { id: 'b', name: 'Bear' } } }] };

    const { container, rerender } = render(
      <StrictMode>
        <Probe view={view1} />
      </StrictMode>,
    );

    rerender(
      <StrictMode>
        <Probe view={view2} />
      </StrictMode>,
    );

    await waitFor(() => {
      expect(container.querySelector('[data-ready="yes"]')).not.toBeNull();
    });
  });

  it('warms styled custom token art, player token choices, and predicted tokens once links load', () => {
    linksLoaded = false;
    const view: GameView = {
      turn: 1,
      myHand: {
        g: { id: 'g', name: 'Gilded Goose', expansionSetCode: 'ELD', rules: ['Create a Food token.'] },
      },
      players: [{
        playerId: 'p1',
        battlefield: {
          t1: {
            id: 't1',
            name: 'Goblin Token',
            ownerId: 'p1',
            controllerId: 'p1',
            isToken: true,
            mageObjectType: 'TOKEN',
            expansionSetCode: 'AFR',
            cardNumber: '',
          },
        },
      }],
    };
    const tokenChoices = { Goblin: 'M10/Goblin' };
    render(
      <WarmProbe
        view={view}
        options={{
          tokenArtOf: (pid) => (pid === 'p1' ? tokenChoices : undefined),
          playerTokenChoices: [tokenChoices],
        }}
      />,
    );

    expect(warmTokenChoices).toHaveBeenCalledWith({ Goblin: 'M10/Goblin' }, 'low');
    expect(warmCards).toHaveBeenCalledTimes(1);
    // Token on board was warmed with the player's chosen M10/Goblin printing.
    expect(warmCards.mock.calls[0][0]).toEqual(
      expect.arrayContaining([
        expect.objectContaining({ name: 'Goblin Token', expansionSetCode: 'M10', setCode: 'M10', imageNumber: 0 }),
      ]),
    );

    // Once scryfall-links.json finishes loading, queued prediction flushes automatically.
    linksLoaded = true;
    linkListener?.();
    expect(warmCards).toHaveBeenCalledTimes(2);
    expect(warmCards.mock.calls[1][0]).toEqual([
      { name: 'Food', expansionSetCode: 'ELD', setCode: 'ELD', imageNumber: 1, isToken: true, mageObjectType: 'TOKEN', cardNumber: '' },
      { name: 'Food', expansionSetCode: 'ELD', setCode: 'ELD', imageNumber: 2, isToken: true, mageObjectType: 'TOKEN', cardNumber: '' },
    ]);
  });
});
