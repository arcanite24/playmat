import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useSettings } from '../stores/settings';
import { DieRollBanner } from './DieRollBanner';
import { useMatchUi } from './matchUi';

describe('DieRollBanner (#486)', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    useMatchUi.setState({ dieRoll: null, zoom: null });
    useSettings.setState((state) => ({ settings: { ...state.settings, animations: true } }));
  });

  afterEach(() => {
    vi.useRealTimers();
    useMatchUi.setState({ dieRoll: null, zoom: null });
  });

  it('animates the die roll and settles on the rolled value with source card', () => {
    useMatchUi.getState().setDieRoll({
      key: 1,
      roll: {
        kind: 'numerical',
        player: 'You',
        count: 1,
        sides: 20,
        results: [17],
        ignored: [],
        sourceName: 'Hoarding Ogre',
        sourceObjectId: 'ogre-1',
      },
      sourceCard: null,
    });

    render(<DieRollBanner />);
    expect(screen.getByRole('status', { name: /You rolled 17/i })).toBeTruthy();
    expect(screen.getByText('Hoarding Ogre')).toBeTruthy();

    act(() => {
      vi.advanceTimersByTime(600);
    });
    expect(screen.getByText('17')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: 'Dismiss die roll' }));
    expect(useMatchUi.getState().dieRoll).toBeNull();
  });
});
