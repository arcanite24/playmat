import { act, fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, test, vi } from 'vitest';
import userEvent from '@testing-library/user-event';
import type { Command, Interaction } from '../../core/game/interaction';
import { ActionCluster } from './ActionCluster';

function interaction(partial: Partial<Interaction>): Interaction {
  return {
    mode: 'priority',
    prompt: null,
    headline: '',
    clickable: new Map(),
    selected: new Set(),
    mainButton: null,
    secondaryButtons: [],
    ...partial,
  };
}

const CANCEL = { label: 'Cancel', command: { type: 'boolean', value: false } as Command, tone: 'danger' as const };

function cluster(props: { interaction: Interaction; undoable?: boolean }) {
  const sent: Command[] = [];
  render(
    <ActionCluster
      awaiting={false}
      status={null}
      canAct
      special={false}
      holdingPriority={false}
      onCommand={(command) => sent.push(command)}
      {...props}
    />,
  );
  return sent;
}

describe('ActionCluster undo', () => {
  test('offers no undo while paying: Cancel rolls the whole spell back (#55)', () => {
    const sent = cluster({ interaction: interaction({ mode: 'payMana', secondaryButtons: [CANCEL] }), undoable: true });
    expect(screen.queryByRole('button', { name: /Undo tap/ })).toBeNull();
    fireEvent.keyDown(window, { key: 'z', ctrlKey: true });
    expect(sent).toEqual([]);
  });

  test('takes back mana tapped at priority while the stack is empty', () => {
    const sent = cluster({ interaction: interaction({}), undoable: true });
    fireEvent.click(screen.getByRole('button', { name: /Undo tap/ }));
    expect(sent).toEqual([{ type: 'action', action: 'UNDO' }]);
  });

  test('has nothing to undo without a saved point', () => {
    cluster({ interaction: interaction({}), undoable: false });
    expect(screen.queryByRole('button', { name: /Undo tap/ })).toBeNull();
  });

  test('Ctrl+Z triggers secondary button with Ctrl+Z shortcut (e.g. Undo attackers)', () => {
    const clear = { label: 'Undo attackers', command: { type: 'string', value: 'clear' } as Command, tone: 'secondary' as const, shortcut: 'Ctrl+Z' };
    const sent = cluster({ interaction: interaction({ mode: 'declareAttackers', secondaryButtons: [clear] }), undoable: false });
    fireEvent.keyDown(window, { key: 'z', ctrlKey: true });
    expect(sent).toEqual([clear.command]);
  });
});

describe('ActionCluster shortcuts', () => {
  const main = { label: 'OK', command: { type: 'boolean', value: true } as Command, tone: 'primary' as const };

  test('Space and Enter answer the main action even without a legacy shortcut label', () => {
    const sent = cluster({ interaction: interaction({ mainButton: main }) });
    fireEvent.keyDown(window, { key: ' ', code: 'Space' });
    fireEvent.keyDown(window, { key: 'Enter' });
    expect(sent).toEqual([main.command, main.command]);
  });

  test.each(['Pay {1}?', 'Use the optional trigger?'])('Space and Enter do not answer a question: %s', async (headline) => {
    const user = userEvent.setup();
    const no = { ...main, label: 'No', command: { type: 'boolean', value: false } as Command };
    const sent = cluster({ interaction: interaction({ mode: 'question', headline, mainButton: no, secondaryButtons: [{ ...main, label: 'Yes' }] }) });
    await user.keyboard(' {Enter} {Enter}');
    expect(sent).toEqual([]);
    fireEvent.keyDown(window, { key: 'Alt', altKey: true });
    expect(screen.queryByText('Space / Enter')).toBeNull();
    expect(screen.getByRole('button', { name: 'No' }).getAttribute('aria-keyshortcuts')).toBeNull();
    await user.keyboard('{Alt>}{Enter}{/Alt}');
    expect(sent).toEqual([main.command]);
    // A deliberate click or Tab to the button still allows an answer.
    screen.getByRole('button', { name: 'No' }).focus();
    await user.keyboard('{Enter}');
    expect(sent).toEqual([main.command, no.command]);
  });

  test('a question can explicitly opt in to the primary shortcut', () => {
    const sent = cluster({ interaction: interaction({ mode: 'question', mainButton: { ...main, shortcut: 'Space' } }) });
    fireEvent.keyDown(window, { key: ' ', code: 'Space' });
    fireEvent.keyDown(window, { key: 'Enter' });
    expect(sent).toEqual([main.command, main.command]);
  });

  test('Alt chooses secondary actions, reveals hints and clears them on blur', () => {
    const sent = cluster({ interaction: interaction({ mainButton: main, secondaryButtons: [CANCEL] }) });
    fireEvent.keyDown(window, { key: 'Alt', altKey: true });
    expect(screen.getByText('Alt+1')).toBeTruthy();
    fireEvent.keyDown(window, { key: 'Enter', altKey: true });
    fireEvent.keyDown(window, { key: '¡', code: 'Digit1', altKey: true });
    fireEvent.keyDown(window, { key: ' ', altKey: true });
    expect(sent).toEqual([CANCEL.command, CANCEL.command]);
    fireEvent.blur(window);
    expect(screen.queryByText('Alt+1')).toBeNull();
  });

  test('does not pass from focused cards, typing, repeats, menus or other dialogs', () => {
    const sent = cluster({ interaction: interaction({ mainButton: main }) });
    const { container } = render(<><textarea /><div role="listitem" tabIndex={0}>Card</div></>);
    fireEvent.keyDown(container.querySelector('textarea')!, { key: 'Enter' });
    fireEvent.keyDown(screen.getByRole('listitem'), { key: 'Enter' });
    fireEvent.keyDown(window, { key: 'Enter', repeat: true });
    fireEvent.keyDown(window, { key: 'Enter', ctrlKey: true });
    const dialog = render(<div role="dialog" />);
    fireEvent.keyDown(window, { key: 'Enter' });
    dialog.unmount();
    const menu = render(<div role="menu" />);
    fireEvent.keyDown(window, { key: 'Enter' });
    menu.unmount();
    expect(sent).toEqual([]);
  });

  test('Alt+Enter on a focused object uses only the secondary action', () => {
    const sent = cluster({ interaction: interaction({ mainButton: main, secondaryButtons: [CANCEL] }) });
    let activated = false;
    render(<div role="button" tabIndex={0} onKeyDown={() => { activated = true; }}>Target</div>);
    fireEvent.keyDown(screen.getByRole('button', { name: 'Target' }), { key: 'Enter', altKey: true });
    expect(sent).toEqual([CANCEL.command]);
    expect(activated).toBe(false);
  });

  test('Alt+Enter never falls back to the focused primary button', async () => {
    const user = userEvent.setup();
    const sent = cluster({ interaction: interaction({ mainButton: main }) });
    screen.getByRole('button', { name: 'OK' }).focus();
    await user.keyboard('{Alt>}{Enter}{/Alt}');
    expect(sent).toEqual([]);
    await user.keyboard('{Enter}');
    expect(sent).toEqual([main.command]);
  });

  test('a clicked button does not keep Space and Enter: they still pass, while a tabbed-to button takes them', async () => {
    const user = userEvent.setup();
    const other = { label: 'Show hand', command: { type: 'string', value: 'other' } as Command, tone: 'secondary' as const };
    const sent = cluster({ interaction: interaction({ mainButton: main, secondaryButtons: [other] }) });
    await user.click(screen.getByRole('button', { name: 'Show hand' }));
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Show hand' }));
    expect(sent).toEqual([other.command]);
    await user.keyboard(' ');
    await user.keyboard('{Enter}');
    expect(sent).toEqual([other.command, main.command, main.command]);
    // reached with the keyboard, the same button answers for itself
    screen.getByRole('button', { name: 'Show hand' }).blur();
    await user.tab();
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Show hand' }));
    await user.keyboard('{Enter}');
    expect(sent).toEqual([other.command, main.command, main.command, other.command]);
  });

  test('waits for the server, but permits payment cancellation with Escape or Alt', () => {
    const sent: Command[] = [];
    render(<ActionCluster interaction={interaction({ mode: 'payMana', mainButton: main, secondaryButtons: [CANCEL] })} awaiting status={null} canAct special={false} holdingPriority={false} onCommand={(command) => sent.push(command)} />);
    fireEvent.keyDown(window, { key: 'Enter' });
    fireEvent.keyDown(window, { key: 'Enter', altKey: true });
    fireEvent.keyDown(window, { key: '1', altKey: true });
    fireEvent.keyDown(window, { key: 'Escape' });
    expect(sent).toEqual([CANCEL.command, CANCEL.command, CANCEL.command]);
  });

  test('only cancellation can interrupt a pending payment', () => {
    const sent: Command[] = [];
    render(<ActionCluster interaction={interaction({ mode: 'payMana', mainButton: main, secondaryButtons: [main, CANCEL] })} awaiting status={null} canAct special={false} holdingPriority={false} onCommand={(command) => sent.push(command)} />);
    fireEvent.keyDown(window, { key: 'Enter', altKey: true });
    fireEvent.keyDown(window, { key: '2', altKey: true });
    expect(sent).toEqual([CANCEL.command]);
  });

  test('says why an answer may be refused, above the button that sends it anyway', () => {
    render(<ActionCluster interaction={interaction({ mode: 'declareBlockers', mainButton: main })} awaiting={false} status={null} canAct special={false} holdingPriority={false} warning="Fear of Being Hunted must be blocked if able." onCommand={() => undefined} />);
    expect(screen.getByRole('alert').textContent).toBe('Fear of Being Hunted must be blocked if able.');
    expect(screen.getByRole('button', { name: 'OK' })).toBeTruthy();
  });

  test('holding Space keeps passing priority across prompts, without double-passing on a quick tap or answering non-priority prompts', () => {
    vi.useFakeTimers();
    try {
      const pass = { label: 'Pass', command: { type: 'boolean', value: false } as Command, tone: 'primary' as const, shortcut: 'Space' };
      const sent: Command[] = [];
      const baseProps = { awaiting: false, status: null, canAct: true, special: false, holdingPriority: false, onCommand: (command: Command) => sent.push(command) };

      // 1) Quick tap sends exactly one pass even if the next priority prompt arrives right away
      const { rerender } = render(<ActionCluster {...baseProps} interaction={interaction({ mode: 'priority', mainButton: pass })} />);
      fireEvent.keyDown(window, { key: ' ', code: 'Space' });
      expect(sent).toEqual([pass.command]);
      act(() => void vi.advanceTimersByTime(100));
      fireEvent.keyUp(window, { key: ' ', code: 'Space' });
      act(() => void vi.advanceTimersByTime(500));
      expect(sent).toEqual([pass.command]);

      // 2) Holding Space while waiting engages hold-to-pass and automatically passes once priority arrives
      sent.length = 0;
      rerender(<ActionCluster {...baseProps} interaction={interaction({ mode: 'waiting', mainButton: null })} />);
      fireEvent.keyDown(window, { key: ' ', code: 'Space' });
      act(() => void vi.advanceTimersByTime(300));
      expect(screen.getByRole('status').textContent).toMatch(/Holding Space/);

      // first priority prompt arrives -> auto-passes after the beat
      rerender(<ActionCluster {...baseProps} interaction={interaction({ mode: 'priority', prompt: { kind: 'priority', message: '1', text: '1', options: {} }, mainButton: pass })} />);
      act(() => void vi.advanceTimersByTime(150));
      expect(sent).toEqual([pass.command]);

      // non-priority prompt (declareAttackers / question) is NEVER auto-answered while Space stays held
      const attack = { label: 'Attack All', command: { type: 'string', value: 'special' } as Command, tone: 'attack' as const, shortcut: 'Space' };
      rerender(<ActionCluster {...baseProps} interaction={interaction({ mode: 'declareAttackers', mainButton: attack })} />);
      act(() => void vi.advanceTimersByTime(400));
      expect(sent).toEqual([pass.command]);

      // releasing Space stops hold-to-pass immediately
      fireEvent.keyUp(window, { key: ' ', code: 'Space' });
      expect(screen.queryByRole('status')).toBeNull();
      rerender(<ActionCluster {...baseProps} interaction={interaction({ mode: 'priority', prompt: { kind: 'priority', message: '2', text: '2', options: {} }, mainButton: pass })} />);
      act(() => void vi.advanceTimersByTime(400));
      expect(sent).toEqual([pass.command]);
    } finally {
      vi.useRealTimers();
    }
  });

  test('pressing F9 toggles off an active F9 skip, F3 cancels it, and clicking the pill cancels it', () => {
    const sent: Command[] = [];
    const onCancelSkip = vi.fn();
    render(
      <ActionCluster
        awaiting={false}
        status={null}
        canAct
        special={false}
        holdingPriority={false}
        interaction={interaction({ mode: 'waiting' })}
        activeSkip="PASS_PRIORITY_UNTIL_MY_NEXT_TURN"
        onCancelSkip={onCancelSkip}
        onCommand={(command) => sent.push(command)}
      />,
    );

    // Active skip pill is visible and clickable to cancel
    const pill = screen.getByRole('button', { name: /Skipping to your turn/i });
    fireEvent.click(pill);
    expect(onCancelSkip).toHaveBeenCalledTimes(1);

    // Pressing F9 again while F9 is active cancels instead of re-sending F9
    fireEvent.keyDown(window, { key: 'F9', code: 'F9' });
    expect(onCancelSkip).toHaveBeenCalledTimes(2);
    expect(sent).toEqual([]);

    // Pressing F3 always cancels skips
    fireEvent.keyDown(window, { key: 'F3', code: 'F3' });
    expect(onCancelSkip).toHaveBeenCalledTimes(3);
  });

  test('displays explored card visually inside GAME_ASK decision corner (#715) and shows scheme sourceLabel (#716)', () => {
    render(
      <ActionCluster
        awaiting={false}
        status={null}
        canAct
        special={false}
        holdingPriority={false}
        interaction={interaction({
          mode: 'question',
          headline: 'Put Ravenous Chupacabra in your graveyard?',
          sourceLabel: 'Scheme: Feed the Machine',
          mainButton: { label: 'No', command: { type: 'boolean', value: false }, tone: 'secondary' },
          secondaryButtons: [{ label: 'Yes', command: { type: 'boolean', value: true }, tone: 'primary' }],
        })}
        cards={[{ id: 'e2', name: 'Ravenous Chupacabra', expansionSetCode: 'RIX', cardNumber: '82' }]}
        onCommand={vi.fn()}
      />,
    );

    expect(screen.getByText('Scheme: Feed the Machine')).toBeTruthy();
    const cardButton = screen.getByRole('button', { name: /card you are looking at/i });
    expect(cardButton.querySelector('[data-card-id="e2"]')).toBeTruthy();
    expect(cardButton.textContent).toContain('Ravenous Chupacabra');
  });
});
