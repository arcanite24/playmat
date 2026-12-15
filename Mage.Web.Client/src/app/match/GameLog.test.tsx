// @vitest-environment happy-dom
import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, test, vi } from 'vitest';
import { createFakeConnection } from '../../test/fakeConnection';

async function load() {
  vi.resetModules();
  const connection = createFakeConnection();
  vi.doMock('../connection', () => connection);
  const { GameLog } = await import('./GameLog');
  const { useMatchUi } = await import('./matchUi');
  return { GameLog, useMatchUi, connection };
}

beforeEach(() => {
  localStorage.clear();
});

describe('GameLog (#249)', () => {
  test('an open log closes on Escape and on a click elsewhere, and stays open while pinned', async () => {
    const { GameLog, useMatchUi } = await load();
    render(
      <>
        <GameLog gameId="g1" notices={[]} canChat={false} view={null} />
        <button type="button">the table</button>
      </>,
    );
    const open = () => act(() => useMatchUi.getState().toggleLog(true));

    open();
    expect(screen.getByRole('complementary', { name: 'Game log and chat' })).toBeTruthy();
    // a click inside the log keeps it open
    fireEvent.pointerDown(screen.getByRole('heading', { name: 'Log' }));
    expect(useMatchUi.getState().logOpen).toBe(true);
    const escape = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true });
    act(() => {
      window.dispatchEvent(escape);
    });
    expect(useMatchUi.getState().logOpen).toBe(false);
    expect(escape.defaultPrevented).toBe(true);

    open();
    fireEvent.pointerDown(screen.getByRole('button', { name: 'the table' }));
    expect(useMatchUi.getState().logOpen).toBe(false);

    open();
    fireEvent.click(screen.getByRole('button', { name: /Pin the log/ }));
    fireEvent.pointerDown(screen.getByRole('button', { name: 'the table' }));
    act(() => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
    });
    expect(useMatchUi.getState().logOpen).toBe(true);
    expect(localStorage.getItem('playmat.logPinned')).toBe('true');
  });

  test('leaves the game chat when unmounted while chatJoin is still in flight', async () => {
    const { GameLog, connection } = await load();
    let resolveJoin!: () => void;
    connection.api.chatFindByGame = vi.fn(async () => 'chat-42');
    connection.api.chatJoin = vi.fn(() => new Promise<void>((resolve) => { resolveJoin = resolve; }));
    connection.api.chatLeave = vi.fn(async () => undefined);

    const { unmount } = render(<GameLog gameId="g42" notices={[]} canChat view={null} />);
    await vi.waitFor(() => expect(connection.api.chatJoin).toHaveBeenCalledWith('chat-42', expect.any(String)));

    unmount();
    expect(connection.api.chatLeave).not.toHaveBeenCalled();

    resolveJoin();
    await vi.waitFor(() => expect(connection.api.chatLeave).toHaveBeenCalledWith('chat-42'));
  });

  test('joins the game chat again after a login on a new connection, without leaving it', async () => {
    const { GameLog, connection } = await load();
    const { useSession } = await import('../stores/session');
    connection.api.chatFindByGame = vi.fn(async () => 'chat-7');
    connection.api.chatJoin = vi.fn(async () => undefined);
    connection.api.chatLeave = vi.fn(async () => undefined);

    const { unmount } = render(<GameLog gameId="g7" notices={[]} canChat view={null} />);
    await vi.waitFor(() => expect(connection.api.chatJoin).toHaveBeenCalledTimes(1));

    // the silent login after a dropped connection: the server dropped us from the chat with the old session
    act(() => useSession.setState((state) => ({ loginCount: state.loginCount + 1 })));
    await vi.waitFor(() => expect(connection.api.chatJoin).toHaveBeenCalledTimes(2));
    expect(connection.api.chatJoin).toHaveBeenLastCalledWith('chat-7', expect.any(String));
    expect(connection.api.chatLeave).not.toHaveBeenCalled();

    unmount();
    expect(connection.api.chatLeave).toHaveBeenCalledWith('chat-7');
  });

  test('opens "What happened" recap scoped to events since the previous turn (#609)', async () => {
    const { GameLog } = await load();
    const { useSession } = await import('../stores/session');
    act(() => useSession.setState({ userName: 'Me' }));
    const replayLog = [
      { messageType: 'GAME', message: "TURN 1 for <font color='#20B2AA'>Me</font> (20 - 20)", turnInfo: 'T1', time: 1 },
      { messageType: 'GAME', message: "<font color='#20B2AA'>Me</font> plays <font color='#B0C4DE' object_id='m1'>Mountain</font>", turnInfo: 'T1.M1', time: 2 },
      { messageType: 'GAME', message: "TURN 2 for <font color='#20B2AA'>Bob</font> (20 - 20)", turnInfo: 'T2', time: 3 },
      { messageType: 'GAME', message: "<font color='#20B2AA'>Bob</font> casts <font color='#FF6347' object_id='s1'>Shock</font>", turnInfo: 'T2.M1', time: 4 },
      { messageType: 'TALK', username: 'Bob', message: 'glhf', time: 5 },
      { messageType: 'GAME', message: "TURN 3 for <font color='#20B2AA'>Me</font> (18 - 20)", turnInfo: 'T3', time: 6 },
    ];
    render(<GameLog gameId="g9" notices={[]} canChat={false} view={null} replayLog={replayLog as never} />);

    fireEvent.click(screen.getByRole('button', { name: 'What just happened (since your last turn)' }));
    expect(screen.getByRole('heading', { name: 'What happened' })).toBeTruthy();
    expect(screen.queryByText(/plays/)).toBeNull();
    expect(screen.getByText(/casts/)).toBeTruthy();
    expect(screen.getByLabelText('Cards involved')).toBeTruthy();

    // Events only hides chat lines
    expect(screen.getByText(/glhf/)).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Events only' }));
    expect(screen.queryByText(/glhf/)).toBeNull();
  });

  test('does not jump back to the bottom when scrolled up and new actions arrive', async () => {
    const { GameLog, useMatchUi } = await load();
    const log1 = [
      { messageType: 'GAME', message: "TURN 1 for <font color='#20B2AA'>Me</font> (20 - 20)", turnInfo: 'T1', time: 1 },
      { messageType: 'GAME', message: "<font color='#20B2AA'>Me</font> plays Mountain", turnInfo: 'T1.M1', time: 2 },
    ];
    const { rerender } = render(<GameLog gameId="g10" notices={[]} canChat={false} view={null} replayLog={log1 as never} />);
    act(() => useMatchUi.getState().toggleLog(true));

    const list = screen.getByRole('list');
    const scrollTo = vi.fn();
    list.scrollTo = scrollTo;
    Object.defineProperty(list, 'scrollHeight', { value: 600, configurable: true });
    Object.defineProperty(list, 'clientHeight', { value: 200, configurable: true });
    Object.defineProperty(list, 'scrollTop', { value: 100, writable: true, configurable: true });

    fireEvent.scroll(list);
    expect(screen.getByRole('button', { name: /Jump to latest/i })).toBeTruthy();
    scrollTo.mockClear();

    const log2 = [
      ...log1,
      { messageType: 'GAME', message: "<font color='#20B2AA'>Me</font> casts Shock", turnInfo: 'T1.M1', time: 3 },
    ];
    rerender(<GameLog gameId="g10" notices={[]} canChat={false} view={null} replayLog={log2 as never} />);

    // Must not yank the user back to the bottom while scrolled up
    expect(scrollTo).not.toHaveBeenCalled();
    expect(screen.getByRole('button', { name: /Jump to latest \(1 new\)/i })).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: /Jump to latest/i }));
    expect(scrollTo).toHaveBeenCalledWith({ top: 600 });
    expect(screen.queryByRole('button', { name: /Jump to latest/i })).toBeNull();
  });
});
