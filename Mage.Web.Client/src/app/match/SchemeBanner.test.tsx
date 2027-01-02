// @vitest-environment happy-dom
import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { events } from '../connection';
import { useMatchUi } from './matchUi';
import { SchemeBanner } from './SchemeBanner';

describe('SchemeBanner (#716)', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    useMatchUi.setState({ activeScheme: null });
  });

  afterEach(() => {
    useMatchUi.setState({ activeScheme: null });
    vi.useRealTimers();
  });

  test('displays both Rust colon format and Java em-dash format from CHATMESSAGE', () => {
    render(<SchemeBanner />);
    act(() => {
      events.dispatch({
        method: 'CHATMESSAGE',
        objectId: 'c1',
        messageId: 10,
        data: { message: 'Scheme in motion: All Shall Smolder: Each opponent loses 3 life.' },
      });
    });
    expect(screen.getByText('All Shall Smolder')).toBeTruthy();
    expect(screen.getByText('Each opponent loses 3 life.')).toBeTruthy();

    act(() => {
      events.dispatch({
        method: 'CHATMESSAGE',
        objectId: 'c1',
        messageId: 11,
        data: { message: 'Scheme in motion \u2014 Your Puny Minds Cannot Fathom: Draw four cards.' },
      });
    });
    expect(screen.getByText('Your Puny Minds Cannot Fathom')).toBeTruthy();
    expect(screen.getByText('Draw four cards.')).toBeTruthy();

    act(() => {
      events.dispatch({
        method: 'CHATMESSAGE',
        objectId: 'c1',
        messageId: 12,
        data: { message: 'Regular chat message' },
      });
    });
    expect(screen.getByText('Your Puny Minds Cannot Fathom')).toBeTruthy();
  });

  test('displays active scheme from CHATMESSAGE and stores it for prompt context', () => {
    render(<SchemeBanner />);
    act(() => {
      events.dispatch({
        method: 'CHATMESSAGE',
        objectId: 'c1',
        messageId: 1,
        data: { message: 'Scheme in motion: Feed the Machine: Discard a card.' },
      });
    });

    expect(screen.getByText('Feed the Machine')).toBeTruthy();
    expect(screen.getByText('Discard a card.')).toBeTruthy();
    expect(useMatchUi.getState().activeScheme?.name).toBe('Feed the Machine');

    fireEvent.click(screen.getByRole('button', { name: 'Dismiss scheme banner' }));
    expect(screen.queryByText('Feed the Machine')).toBeNull();
    expect(useMatchUi.getState().activeScheme).toBeNull();
  });

  test('pauses auto-dismiss while hovered', () => {
    render(<SchemeBanner />);
    act(() => {
      events.dispatch({
        method: 'CHATMESSAGE',
        objectId: 'c1',
        messageId: 2,
        data: { message: 'Scheme in motion: All Shall Smolder: Deal 3 damage.' },
      });
    });

    const banner = screen.getByRole('status');
    fireEvent.pointerEnter(banner);
    act(() => { vi.advanceTimersByTime(10_000); });
    expect(screen.getByText('All Shall Smolder')).toBeTruthy();

    fireEvent.pointerLeave(banner);
    act(() => { vi.advanceTimersByTime(8_000); });
    expect(screen.queryByText('All Shall Smolder')).toBeNull();
  });

  test('shows structured GameView.activeScheme and keeps it visible while resolving (#716)', () => {
    render(
      <SchemeBanner
        view={{ activeScheme: { name: 'Choose Your Champion', text: 'Each opponent sacrifices a creature.' } } as never}
      />,
    );
    expect(screen.getByText('Choose Your Champion')).toBeTruthy();
    expect(screen.getByText('Each opponent sacrifices a creature.')).toBeTruthy();
    act(() => { vi.advanceTimersByTime(10_000); });
    expect(screen.getByText('Choose Your Champion')).toBeTruthy();
  });
});
