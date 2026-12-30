import { QueryClientProvider } from '@tanstack/react-query';
import { act, fireEvent, render, screen } from '@testing-library/react';
import { useSyncExternalStore } from 'react';
import { MemoryRouter } from 'react-router-dom';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { GameSession } from '../../core/game/gameSession';
import { EventBus } from '../../core/rpc/EventBus';
import type { ServerEvent } from '../../core/rpc/RpcClient';
import type { Api } from '../../protocol/generated/api';
import { loadTestCatalog } from '../../test/catalog';
import { api, rpc } from '../connection';
import { queryClient } from '../queries';
import { useDecks } from '../stores/decks';
import { usePlay } from '../stores/play';
import { useSession } from '../stores/session';
import { useSettings } from '../stores/settings';
import { rememberLook } from '../support/supportData';
import { MatchStage } from './MatchStage';
import type { MatCloth } from './playmats';

vi.mock('./MatPrint', () => ({
  MatPrint: ({ cloth, enabled }: { cloth: MatCloth | null; enabled: boolean }) => <div data-cloth={cloth?.id} data-print={enabled} />,
}));

beforeEach(() => {
  vi.useFakeTimers();
  loadTestCatalog();
  queryClient.setQueryData(['serverInfo'], { accounts: true });
  useSession.setState({ phase: 'signedIn', userName: 'Alice' });
  usePlay.setState({ deckId: 'starter:test', returnPath: null });
  useDecks.setState({
    saved: [], sleeves: { 'starter:test': '#6e3f24' },
    starters: [{ file: 'test', name: 'Test', cards: 60, cover: { name: 'Forest', setCode: 'M21', cardNumber: '274' } }],
  });
  useSettings.getState().update({ matCloth: 'sand', matArt: 'deck', sound: false });
  rememberLook({ name: 'Alice', sleeve: '#20302b', cloth: 'navy' });
  rememberLook({ name: 'Bob', sleeve: '#1f2a44', cloth: 'plum' });
});

afterEach(() => {
  queryClient.clear();
  vi.clearAllTimers();
  vi.useRealTimers();
});

function match(watch = false) {
  const bus = new EventBus(rpc);
  const session = new GameSession(api, bus, { gameId: 'g1', playerId: watch ? null : 'me', mode: watch ? 'watch' : 'play' });
  const state = {
    ...session.getState(),
    view: { players: [
      { playerId: 'me', name: 'Alice', life: 20, handCount: 1 },
      { playerId: 'them', name: 'Bob', life: 20, handCount: 1 },
    ] },
  };
  const rendered = render(<QueryClientProvider client={queryClient}><MemoryRouter><MatchStage session={session} state={state} /></MemoryRouter></QueryClientProvider>);
  return { ...rendered, dispose: () => { rendered.unmount(); session.dispose(); bus.dispose(); } };
}

test('the own seat uses the local deck sleeve and cloth immediately, even while the server look is stale', () => {
  const { container, dispose } = match();
  const ownPlate = container.querySelector('[data-object-id="me"]');
  expect(ownPlate).toBeTruthy();
  expect(container.querySelector('[data-cloth="sand"]')).toBeTruthy();
  expect(container.querySelector('[data-cloth="plum"]')).toBeTruthy();
  expect(container.querySelector('[data-cloth="navy"]')).toBeNull();
  expect(ownPlate?.getAttribute('style')).toContain('#6e3f24');
  act(() => useSettings.getState().update({ matCloth: 'teal' }));
  expect(container.querySelector('[data-cloth="teal"]')).toBeTruthy();
  act(() => useDecks.setState({ sleeves: { 'starter:test': '#24403f' } }));
  expect(ownPlate?.getAttribute('style')).toContain('#24403f');
  act(() => rememberLook({ name: 'Alice', sleeve: '#5a2320', cloth: 'oxblood' }));
  expect(ownPlate?.getAttribute('style')).toContain('#24403f');
  expect(container.querySelector('[data-cloth="teal"]')).toBeTruthy();
  act(() => useSettings.getState().update({ matArt: 'none' }));
  expect(container.querySelectorAll('[data-print="false"]').length).toBe(2);
  dispose();
});

test('watching uses the seated players server looks and contrasts identical sleeves', () => {
  rememberLook({ name: 'Alice', sleeve: '#1f2a44', cloth: 'navy' });
  const { container, dispose } = match(true);
  expect(container.querySelector('[data-cloth="navy"]')).toBeTruthy();
  expect(container.querySelector('[data-cloth="sand"]')).toBeNull();
  const ownPlate = container.querySelector('[data-object-id="me"]');
  const theirPlate = container.querySelector('[data-object-id="them"]');
  expect(ownPlate?.getAttribute('style')).toContain('#1f2a44');
  expect(theirPlate?.getAttribute('style')).not.toContain('#1f2a44');
  dispose();
});

test('4-player tables place opponent names above their land row and outline the active player board', () => {
  const bus = new EventBus(rpc);
  const session = new GameSession(api, bus, { gameId: 'g4', playerId: 'me', mode: 'play' });
  const state = {
    ...session.getState(),
    view: {
      activePlayerId: 'p2',
      players: [
        { playerId: 'me', name: 'Alice', life: 40, handCount: 7, isActive: false },
        { playerId: 'p2', name: 'Kismet', life: 40, handCount: 7, isActive: true },
        { playerId: 'p3', name: 'AI 1', life: 40, handCount: 7, isActive: false, isHuman: false },
        { playerId: 'p4', name: 'AI 2', life: 40, handCount: 7, isActive: false, isHuman: false },
      ],
    },
  };
  const { container, dispose } = (() => {
    const rendered = render(<QueryClientProvider client={queryClient}><MemoryRouter><MatchStage session={session} state={state} /></MemoryRouter></QueryClientProvider>);
    return { ...rendered, dispose: () => { rendered.unmount(); session.dispose(); bus.dispose(); } };
  })();

  const seatNames = [...container.querySelectorAll('[class*="seatName"]')].filter((el) => el.textContent && !el.className.includes('Active') || el.textContent === 'Kismet');
  const kismetLabel = [...container.querySelectorAll('span')].find((el) => el.textContent === 'Kismet' && el.className.includes('seatName')) as HTMLElement | undefined;
  expect(kismetLabel).toBeTruthy();
  expect(seatNames.length).toBeGreaterThanOrEqual(3);
  const landRows = [...container.querySelectorAll('[data-label="Lands & permanents"]')] as HTMLElement[];
  const kismetLandsTop = parseFloat(landRows[0].style.top);
  expect(parseFloat(kismetLabel!.style.top)).toBeLessThan(kismetLandsTop);

  // active turn frame is rendered for the active player's board only
  const activeFrames = container.querySelectorAll('[class*="activeBoard"]');
  expect(activeFrames).toHaveLength(1);
  dispose();
});

test('mixed battlefield and exile targeting offers both an Exile / graveyard picker button and clickable Exile viewer', () => {
  const listeners = new Set<(event: ServerEvent) => void>();
  const bus = new EventBus({
    onEvent: (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    onSessionStart: () => () => undefined,
    onStatus: () => () => undefined,
  });
  const sendPlayerUUID = vi.fn(async () => undefined);
  const testApi = { sendPlayerUUID } as unknown as Api;
  const session = new GameSession(testApi, bus, { gameId: 'g-mix', playerId: 'me', mode: 'play' });
  let messageId = 0;
  const emit = (method: ServerEvent['method'], data: unknown) =>
    act(() => listeners.forEach((listener) => listener({ method, data, objectId: 'g-mix', messageId: ++messageId } as ServerEvent)));

  function LiveStage() {
    const state = useSyncExternalStore(session.store.subscribe, session.store.getState);
    return <MatchStage session={session} state={state} />;
  }

  const rendered = render(<QueryClientProvider client={queryClient}><MemoryRouter><LiveStage /></MemoryRouter></QueryClientProvider>);
  emit('GAME_TARGET', {
    message: 'Select permanent you control with a time counter or suspended card you own to ADD a time counter to (selected 0)',
    required: false,
    targets: ['bf1', 'ex1'],
    options: { chosenTargets: [] },
    gameView: {
      myPlayerId: 'me',
      activePlayerId: 'me',
      turn: 5,
      step: 'PRECOMBAT_MAIN',
      players: [
        {
          playerId: 'me',
          name: 'Alice',
          life: 40,
          handCount: 0,
          battlefield: { bf1: { id: 'bf1', name: 'Rotating Fireplace' } },
          exile: { ex1: { id: 'ex1', name: 'The Ninth Doctor' } },
        },
        { playerId: 'them', name: 'Bob', life: 40, handCount: 0 },
      ],
    },
  });

  // opens the off-board picker from ActionCluster without blocking the board
  fireEvent.click(screen.getByRole('button', { name: 'Exile / graveyard (1)' }));
  expect(screen.getByRole('dialog', { name: 'Choose cards' })).toBeTruthy();

  // "See the board" closes the mixed picker back to the board
  fireEvent.click(screen.getByRole('button', { name: 'See the board' }));
  expect(screen.queryByRole('dialog', { name: 'Choose cards' })).toBeNull();

  // clicking The Ninth Doctor inside the mixed picker sends its uuid
  fireEvent.click(screen.getByRole('button', { name: 'Exile / graveyard (1)' }));
  const picker = screen.getByRole('dialog', { name: 'Choose cards' });
  const ninthInPicker = picker.querySelector('[data-card-id="ex1"]') as HTMLButtonElement;
  expect(ninthInPicker).toBeTruthy();
  fireEvent.click(ninthInPicker);
  expect(sendPlayerUUID).toHaveBeenCalledWith('g-mix', 'ex1');

  // server responds with updated multi-target prompt (ex1 chosen); the mixed picker stays open with ex1 pressed
  emit('GAME_TARGET', {
    message: 'Select permanent you control with a time counter or suspended card you own to ADD a time counter to (selected 1)',
    required: false,
    targets: ['bf1', 'ex1'],
    options: { chosenTargets: ['ex1'] },
    gameView: {
      myPlayerId: 'me',
      activePlayerId: 'me',
      turn: 5,
      step: 'PRECOMBAT_MAIN',
      players: [
        {
          playerId: 'me',
          name: 'Alice',
          life: 40,
          handCount: 0,
          battlefield: { bf1: { id: 'bf1', name: 'Rotating Fireplace' } },
          exile: { ex1: { id: 'ex1', name: 'The Ninth Doctor' } },
        },
        { playerId: 'them', name: 'Bob', life: 40, handCount: 0 },
      ],
    },
  });

  const updatedPicker = screen.getByRole('dialog', { name: 'Choose cards' });
  const ninthStillInPicker = updatedPicker.querySelector('[data-card-id="ex1"]') as HTMLButtonElement;
  expect(ninthStillInPicker).toBeTruthy();
  expect(ninthStillInPicker.getAttribute('aria-pressed')).toBe('true');

  // the next question (REMOVE) starts with the picker closed, and so does a later ADD
  for (const verb of ['REMOVE a time counter from', 'ADD a time counter to']) {
    emit('GAME_TARGET', {
      message: `Select permanent you control with a time counter or suspended card you own to ${verb} (selected 0)`,
      required: false,
      targets: ['bf1', 'ex1'],
      options: { chosenTargets: verb.startsWith('ADD') ? ['ex1'] : [] },
      gameView: {
        myPlayerId: 'me',
        activePlayerId: 'me',
        turn: 5,
        step: 'PRECOMBAT_MAIN',
        players: [
          { playerId: 'me', name: 'Alice', life: 40, handCount: 0, battlefield: { bf1: { id: 'bf1', name: 'Rotating Fireplace' } }, exile: { ex1: { id: 'ex1', name: 'The Ninth Doctor' } } },
          { playerId: 'them', name: 'Bob', life: 40, handCount: 0 },
        ],
      },
    });
    expect(screen.queryByRole('dialog', { name: 'Choose cards' })).toBeNull();
  }
  fireEvent.click(screen.getByRole('button', { name: 'Exile / graveyard (1)' }));

  // closing the picker returns to the board, where opening Your exile directly also allows picking it
  fireEvent.click(screen.getByRole('button', { name: 'See the board' }));
  expect(screen.queryByRole('dialog', { name: 'Choose cards' })).toBeNull();

  const exilePile = screen.getByRole('button', { name: /Your exile/i });
  fireEvent.click(exilePile);
  const viewer = screen.getByRole('dialog', { name: 'Your exile' });
  const ninthInViewer = viewer.querySelector('[data-card-id="ex1"]') as HTMLButtonElement;
  expect(ninthInViewer.tagName).toBe('BUTTON');
  expect(ninthInViewer.getAttribute('aria-pressed')).toBe('true');
  fireEvent.click(ninthInViewer);
  expect(sendPlayerUUID).toHaveBeenCalledTimes(2);

  rendered.unmount();
  session.dispose();
  bus.dispose();
});

function targetStage() {
  const listeners = new Set<(event: ServerEvent) => void>();
  const bus = new EventBus({
    onEvent: (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    onSessionStart: () => () => undefined,
    onStatus: () => () => undefined,
  });
  const sendPlayerUUID = vi.fn(async () => undefined);
  const session = new GameSession({ sendPlayerUUID } as unknown as Api, bus, { gameId: 'g-pick', playerId: 'me', mode: 'play' });
  let messageId = 0;
  function LiveStage() {
    const state = useSyncExternalStore(session.store.subscribe, session.store.getState);
    return <MatchStage session={session} state={state} />;
  }
  const rendered = render(<QueryClientProvider client={queryClient}><MemoryRouter><LiveStage /></MemoryRouter></QueryClientProvider>);
  const ask = (message: string) => act(() => listeners.forEach((listener) => listener({
    method: 'GAME_TARGET',
    objectId: 'g-pick',
    messageId: ++messageId,
    data: {
      message, flag: true, targets: ['bear', 'elf', 'them'], options: { queryType: 'PICK_TARGET' },
      gameView: {
        myPlayerId: 'me', activePlayerId: 'me', turn: 5, step: 'PRECOMBAT_MAIN',
        players: [
          { playerId: 'me', name: 'Alice', life: 20, handCount: 0, battlefield: { elf: { id: 'elf', name: 'Arbor Elf', cardTypes: ['CREATURE'] } } },
          { playerId: 'them', name: 'Bob', life: 20, handCount: 0, battlefield: { bear: { id: 'bear', name: 'Grizzly Bears', cardTypes: ['CREATURE'] } } },
        ],
      },
    },
  } as unknown as ServerEvent)));
  const tap = (id: string) => fireEvent.click(rendered.container.querySelector(`[data-object-id="${id}"]`)!);
  return { ask, tap, sendPlayerUUID, dispose: () => { rendered.unmount(); session.dispose(); bus.dispose(); } };
}

test('with Confirm targets on, a tapped target can be changed or let go before it is sent', () => {
  useSettings.getState().update({ confirmTargets: true });
  const { ask, tap, sendPlayerUUID, dispose } = targetStage();
  const confirm = () => screen.queryByRole('button', { name: /confirm target/i });
  ask('Select target creature (Flametongue Kavu)');
  expect(confirm()).toBeNull();
  tap('elf');
  expect(screen.getByText('Target Arbor Elf?')).toBeTruthy();
  tap('elf');
  expect(confirm()).toBeNull();
  tap('elf');
  tap('bear');
  expect(screen.getByText('Target Grizzly Bears?')).toBeTruthy();
  expect(sendPlayerUUID).not.toHaveBeenCalled();

  // another question starts with nothing picked, even over the same targets
  ask('Select another target creature');
  expect(confirm()).toBeNull();
  tap('bear');
  fireEvent.click(confirm()!);
  expect(sendPlayerUUID).toHaveBeenCalledTimes(1);
  expect(sendPlayerUUID).toHaveBeenCalledWith('g-pick', 'bear');
  // still shown as picked until the server answers
  expect(screen.getByText('Target Grizzly Bears?')).toBeTruthy();
  dispose();
});

test('with Confirm targets off, a tapped target is sent at once', () => {
  useSettings.getState().update({ confirmTargets: false });
  const { ask, tap, sendPlayerUUID, dispose } = targetStage();
  ask('Select target creature (Flametongue Kavu)');
  tap('bear');
  expect(sendPlayerUUID).toHaveBeenCalledWith('g-pick', 'bear');
  dispose();
});

test('Escape opens and closes the Arena-style pause menu when nothing is being cancelled', () => {
  const { dispose } = match();
  expect(screen.queryByRole('dialog', { name: 'Match menu' })).toBeNull();

  // Open via Escape
  fireEvent.keyDown(window, { key: 'Escape' });
  const dialog = screen.getByRole('dialog', { name: 'Match menu' });
  expect(dialog.textContent).toContain('Resume match');
  expect(dialog.textContent).toContain('Settings');
  expect(dialog.textContent).toContain('Concede');

  // Close via Escape
  fireEvent.keyDown(dialog, { key: 'Escape' });
  expect(screen.queryByRole('dialog', { name: 'Match menu' })).toBeNull();

  // Open again and close via Resume match button
  fireEvent.keyDown(window, { key: 'Escape' });
  fireEvent.click(screen.getByRole('button', { name: 'Resume match' }));
  expect(screen.queryByRole('dialog', { name: 'Match menu' })).toBeNull();
  dispose();
});

test('Escape closes an open unpinned GameLog before opening the pause menu', () => {
  const { dispose } = match();
  fireEvent.click(screen.getByRole('button', { name: /log/i }));
  expect(screen.queryByRole('dialog', { name: 'Match menu' })).toBeNull();

  fireEvent.keyDown(window, { key: 'Escape' });
  expect(screen.queryByRole('dialog', { name: 'Match menu' })).toBeNull();

  // Now that the log is closed, a second Escape opens the pause menu
  fireEvent.keyDown(window, { key: 'Escape' });
  expect(screen.getByRole('dialog', { name: 'Match menu' })).toBeTruthy();
  dispose();
});

test('Escape cancels a cancelable payMana prompt instead of opening the pause menu', () => {
  const bus = new EventBus(rpc);
  const sendPlayerBoolean = vi.fn().mockResolvedValue(true);
  const session = new GameSession({ ...api, sendPlayerBoolean } as unknown as Api, bus, { gameId: 'g-mana', playerId: 'me', mode: 'play' });
  const view = {
    players: [
      { playerId: 'me', name: 'Alice', life: 20, handCount: 1 },
      { playerId: 'them', name: 'Bob', life: 20, handCount: 1 },
    ],
  };
  const Live = () => <MatchStage session={session} state={useSyncExternalStore(session.store.subscribe, () => session.getState())} />;
  const rendered = render(
    <QueryClientProvider client={queryClient}>
      <MemoryRouter>
        <Live />
      </MemoryRouter>
    </QueryClientProvider>,
  );
  act(() => bus.dispatch(({
    method: 'GAME_PLAY_MANA',
    objectId: 'g-mana',
    data: {
      message: 'Pay {1}{R}',
      gameView: view,
      options: { special: false },
    },
  } as unknown as ServerEvent)));

  fireEvent.keyDown(window, { key: 'Escape' });
  expect(screen.queryByRole('dialog', { name: 'Match menu' })).toBeNull();
  expect(sendPlayerBoolean).toHaveBeenCalledWith('g-mana', false);
  rendered.unmount();
  session.dispose();
  bus.dispose();
});
