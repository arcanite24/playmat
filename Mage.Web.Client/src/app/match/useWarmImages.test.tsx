// @vitest-environment happy-dom
import { StrictMode } from 'react';
import { render, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { GameView } from '../../protocol/generated/views';
import { useInitialImagesReady } from './useWarmImages';

vi.mock('../ui/imageCache', () => ({
  warmCards: vi.fn(),
  warmImage: vi.fn(() => Promise.resolve()),
  warmCardsReady: vi.fn(() => Promise.resolve()),
}));

function Probe({ view }: { view: GameView | null }) {
  const ready = useInitialImagesReady(view, 50);
  return <div data-ready={ready ? 'yes' : 'no'} />;
}

describe('useInitialImagesReady', () => {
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
});
