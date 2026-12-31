// @vitest-environment happy-dom
import { cleanup, fireEvent, render, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useSession } from '../stores/session';
import { Versus } from './Versus';

vi.mock('./careerData', () => ({
  useCareerLook: () => null,
}));

vi.mock('./careerSound', () => ({
  playCareerCue: vi.fn(),
}));

vi.mock('./Portraits', () => ({
  CardArt: ({ name, className }: { name: string; className?: string }) => <div data-testid="card-art" className={className}>{name}</div>,
  Pips: ({ colors }: { colors?: string }) => (colors ? <span data-testid="pips">{colors}</span> : null),
}));

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe('Versus', () => {
  it('renders a duelist medallion instead of CardArt for hidden-deck opponents and shows h2h record', () => {
    useSession.setState({ userName: 'Neri' });
    const { getByText, queryAllByTestId, container } = render(
      <Versus
        kicker="Ranked · Bronze 1"
        opponent={{
          name: 'Lyra Stormquill',
          avatar: 'owl',
          tagline: 'Commander devotee',
          deckHidden: true,
          record: { won: 3, lost: 1 },
        }}
        deck={{ name: "Krenko's Goblin Horde", art: { name: 'Krenko, Mob Boss' }, colors: 'R' }}
        stakes={['Win: +1 pip', 'Losses cost nothing in Bronze']}
        onFight={async () => undefined}
        onClose={() => undefined}
      />,
    );

    const dialog = document.body.querySelector('[role="dialog"]')!;
    expect(dialog.textContent).toContain('Ranked · Bronze 1');
    expect(dialog.textContent).toContain('Hidden deck');
    expect(dialog.textContent).toContain('Record 3-1');
    expect(getByText('Win: +1 pip')).toBeTruthy();
    expect(getByText('Losses cost nothing in Bronze')).toBeTruthy();

    // Only the player's deck renders CardArt; the hidden opponent uses the duelist medallion backdrop.
    const arts = queryAllByTestId('card-art');
    expect(arts).toHaveLength(1);
    expect(arts[0].textContent).toBe("Krenko's Goblin Horde");
    expect(document.body.querySelector('[data-medallion="them"]')).not.toBeNull();
    expect(container).toBeTruthy();
  });

  it('renders opponent CardArt, quote line, and handles fight/error/escape lifecycle', async () => {
    useSession.setState({ userName: 'Neri' });
    const onClose = vi.fn();
    let rejectFight!: (err: Error) => void;
    const onFight = vi.fn(() => new Promise<void>((_, reject) => {
      rejectFight = reject;
    }));

    const { getByRole, getByText, queryAllByTestId } = render(
      <Versus
        kicker="Campaign · Chapter 2"
        opponent={{
          name: 'Ash Boss',
          avatar: 'flame',
          cover: { name: 'Shivan Dragon' },
          colors: 'R',
          boss: true,
          line: 'Bring your best hand.',
        }}
        deck={{ name: 'Azorius Control', colors: 'WU' }}
        stakes={['Win: +80 coins']}
        onFight={onFight}
        onClose={onClose}
      />,
    );

    expect(queryAllByTestId('card-art')).toHaveLength(1);
    expect(document.body.querySelector('[data-medallion="you"]')).not.toBeNull();
    expect(getByText('Bring your best hand.')).toBeTruthy();
    expect(document.body.querySelector('[class*="them"] [class*="sideArt"]')).not.toBeNull();

    fireEvent.click(getByRole('button', { name: 'Fight' }));
    expect(onFight).toHaveBeenCalledTimes(1);

    // Escape is ignored while shuffling up / busy.
    fireEvent.keyDown(window, { key: 'Escape' });
    expect(onClose).not.toHaveBeenCalled();

    rejectFight(new Error('Server busy'));
    await waitFor(() => expect(getByRole('alert').textContent).toContain('Server busy'));

    fireEvent.keyDown(window, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});
