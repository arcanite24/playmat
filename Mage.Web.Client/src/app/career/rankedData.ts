import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { useEffect, useMemo } from 'react';
import { create } from 'zustand';
import type {
  DeckCardLists as WireDeck,
  LadderMatch,
  LadderMatchFound,
  LadderPlayOptions,
  LadderPrefs,
  LadderState,
} from '../../protocol/generated/views';
import { toWire } from '../decks/deckModel';
import { useT } from '../i18n';
import { api, events } from '../connection';
import { queryClient } from '../queries';
import { useDecks, type RosterDeck } from '../stores/decks';
import { useEvents } from '../stores/events';
import { useGames } from '../stores/games';
import { readJson, writeJson } from '../stores/persist';
import { usePlay } from '../stores/play';
import { useSession } from '../stores/session';
import { warmMatch } from './careerData';
import { warmDeck } from '../ui/imageCache';
import { useCeremonies } from './ceremonies';
import type { ArtCard } from './Portraits';
import { rewardsPath } from './progressModel';
import {
  DEFAULT_LADDER_PREFS,
  isRankedCandidate,
  normalizeLadderPrefs,
  rankedDeckType,
  seasonSeenKey,
  type ResolvedLadderPrefs,
} from './rankedModel';

/** Ranked (#431) from the server: a format's standing, matchmaking queue, preferences, starting a game and what it did. */

const PREFS_STORAGE_KEY = 'playmat.ladderPrefs';

const KEY = {
  state: (format: string, queue: string) => ['career', 'ranked', 'state', format, queue],
  opponent: (format: string, queue: string) => ['career', 'ranked', 'opponent', format, queue],
  result: (tableId: string) => ['career', 'ranked', 'result', tableId],
  gameDeck: (gameId: string) => ['career', 'ranked', 'gameDeck', gameId],
  mythic: (format: string, queue: string, includeBots: boolean) => ['career', 'ranked', 'mythic', format, queue, includeBots],
  legalDecks: (format: string, signature: string) => ['career', 'ranked', 'legalDecks', format, signature],
  prefs: ['career', 'ranked', 'prefs'],
} as const;

export const RANKED_PATH = '/career/ranked';

export function rankedPath(format: string, tableId?: string | null, queue: RankedQueue = 'open'): string {
  const params = new URLSearchParams({ format });
  if (queue === 'bo3' || queue === 'pod') params.set('queue', queue);
  if (tableId) params.set('table', tableId);
  return `${RANKED_PATH}?${params.toString()}`;
}

function leagueReturnPath(format: string, tableId?: string | null): string {
  const params = new URLSearchParams({ format });
  if (tableId) params.set('table', tableId);
  return `/career/league?${params.toString()}`;
}

function useSignedIn(): boolean {
  return useSession((state) => state.phase === 'signedIn');
}

/** the ranked queues: Open (Bo1 / 1v1), Bo3 (#435), 4-Player Commander Pod, and the Career League (#433) */
export type RankedQueue = 'open' | 'bo3' | 'pod' | 'league';

export function readStoredLadderPrefs(): ResolvedLadderPrefs {
  return normalizeLadderPrefs(readJson<LadderPrefs>(PREFS_STORAGE_KEY, DEFAULT_LADDER_PREFS));
}

function writeStoredLadderPrefs(prefs: ResolvedLadderPrefs): void {
  writeJson(PREFS_STORAGE_KEY, prefs);
}

/** Persisted Ranked / League player toggles with server RPC sync and localStorage fallback. */
export function useLadderPrefs(statePrefs?: LadderPrefs | null) {
  const signedIn = useSignedIn();
  const stored = useMemo(() => readStoredLadderPrefs(), []);
  const query = useQuery({
    queryKey: KEY.prefs,
    queryFn: async () => {
      try {
        const fromServer = await api.ladderPrefsGet();
        const resolved = normalizeLadderPrefs(fromServer);
        writeStoredLadderPrefs(resolved);
        return resolved;
      } catch {
        return readStoredLadderPrefs();
      }
    },
    enabled: signedIn,
    initialData: () => (statePrefs ? normalizeLadderPrefs(statePrefs) : stored),
    staleTime: 60_000,
  });

  useEffect(() => {
    if (!statePrefs) return;
    const resolved = normalizeLadderPrefs(statePrefs);
    writeStoredLadderPrefs(resolved);
    queryClient.setQueryData(KEY.prefs, resolved);
  }, [statePrefs]);

  return {
    prefs: query.data ?? stored,
    isPending: query.isPending,
    update: saveLadderPrefs,
  };
}

export async function saveLadderPrefs(patch: Partial<ResolvedLadderPrefs>): Promise<ResolvedLadderPrefs> {
  const current = queryClient.getQueryData<ResolvedLadderPrefs>(KEY.prefs) ?? readStoredLadderPrefs();
  const optimistic: ResolvedLadderPrefs = { ...current, ...patch };
  writeStoredLadderPrefs(optimistic);
  queryClient.setQueryData(KEY.prefs, optimistic);
  try {
    const saved = await api.ladderPrefsSet(patch);
    const resolved = normalizeLadderPrefs({ ...optimistic, ...saved });
    writeStoredLadderPrefs(resolved);
    queryClient.setQueryData(KEY.prefs, resolved);
    return resolved;
  } catch {
    return optimistic;
  }
}

export function useRankedState(format: string, enabled = true, queue: RankedQueue = 'open') {
  return useQuery({
    queryKey: KEY.state(format, queue),
    queryFn: () => api.ladderState(format, queue),
    enabled: useSignedIn() && enabled,
    staleTime: 0,
    placeholderData: keepPreviousData,
  });
}

export function useRankedOpponent(format: string, enabled = true, queue: RankedQueue = 'open') {
  return useQuery({
    queryKey: KEY.opponent(format, queue),
    queryFn: () => api.ladderOpponent(format, queue),
    enabled: useSignedIn() && enabled,
    staleTime: 0,
    placeholderData: keepPreviousData,
  });
}

export function useRankedGameDeck(gameId: string | null) {
  return useQuery({
    queryKey: KEY.gameDeck(gameId ?? ''),
    queryFn: () => api.ladderGameDeck(gameId!),
    enabled: useSignedIn() && !!gameId,
    staleTime: Infinity,
  });
}

export function useMythicStandings(format: string, queue: RankedQueue = 'open', includeBots = true, enabled = true) {
  return useQuery({
    queryKey: KEY.mythic(format, queue, includeBots),
    queryFn: () => api.ladderMythicStandings(format, queue, includeBots),
    enabled: useSignedIn() && enabled && format !== 'limited',
    staleTime: 30_000,
    placeholderData: keepPreviousData,
  });
}

/** Validates candidate decks from the player's library against the server's format validator and returns only legal decks. */
export function useLegalRankedDecks(format: string, choices: readonly RosterDeck[], loaded: boolean) {
  const signedIn = useSignedIn();
  const candidates = useMemo(() => choices.filter((deck) => isRankedCandidate(deck, format)), [choices, format]);
  const signature = useMemo(
    () => candidates.map((d) => `${d.id}:${d.updatedAt ?? 0}:${d.cardCount}:${d.sideboardCount ?? 0}`).join('|'),
    [candidates],
  );
  return useQuery({
    queryKey: KEY.legalDecks(format, signature),
    queryFn: async () => {
      if (candidates.length === 0) return [] as RosterDeck[];
      const deckType = rankedDeckType(format);
      const loadList = useDecks.getState().loadList;
      const legal: RosterDeck[] = [];
      const BATCH = 6;
      for (let i = 0; i < candidates.length; i += BATCH) {
        const slice = candidates.slice(i, i + BATCH);
        const results = await Promise.all(
          slice.map(async (deck) => {
            try {
              const list = await loadList(deck.id);
              const check = await api.deckValidate(deckType, toWire(list));
              if (!check?.valid) return null;
              return {
                ...deck,
                sideboardCount: deck.sideboardCount || list.sideboard.reduce((sum, c) => sum + c.amount, 0),
              };
            } catch {
              return null;
            }
          }),
        );
        for (const item of results) {
          if (item) legal.push(item);
        }
      }
      const fits = (deck: RosterDeck) => (deck.format ?? deck.starter?.format ?? '').toLowerCase().includes(format);
      return legal.sort((a, b) => {
        const byFormat = Number(fits(b)) - Number(fits(a));
        if (byFormat !== 0) return byFormat;
        const bySaved = Number(!b.starter) - Number(!a.starter);
        if (bySaved !== 0) return bySaved;
        return a.name.localeCompare(b.name);
      });
    },
    enabled: signedIn && loaded && format !== 'limited',
    staleTime: 5 * 60_000,
  });
}

/** a finished ranked table's result; asked again a few times, since the game can be left a moment before it's counted */
export function useRankedResult(tableId: string | null) {
  return useQuery({
    queryKey: KEY.result(tableId ?? ''),
    queryFn: async () => {
      const result = await api.ladderResult(tableId!);
      if (!result) throw new Error('not counted yet');
      return result;
    },
    enabled: useSignedIn() && !!tableId,
    retry: 4,
    retryDelay: (attempt) => 400 * (attempt + 1),
    staleTime: Infinity,
  });
}

export interface LadderQueueDeckInfo {
  name: string;
  art?: ArtCard | null;
  colors?: string;
}

export interface LadderQueueStoreState {
  phase: 'idle' | 'searching' | 'matched';
  format: string | null;
  queue: RankedQueue | null;
  pod: boolean;
  waitSecs: number;
  elapsedSecs: number;
  startedAt: number | null;
  matched: LadderMatchFound | null;
  deck: LadderQueueDeckInfo | null;
  stakes: string[];
  kicker: string;
  error: string | null;
  reset(): void;
}

const IDLE_QUEUE = {
  phase: 'idle' as const,
  format: null,
  queue: null,
  pod: false,
  waitSecs: 10,
  elapsedSecs: 0,
  startedAt: null,
  matched: null,
  deck: null,
  stakes: [] as string[],
  kicker: '',
  error: null,
};

export const useLadderQueue = create<LadderQueueStoreState>((set) => ({
  ...IDLE_QUEUE,
  reset() {
    set(IDLE_QUEUE);
  },
}));

function matchReturnPath(format: string, queue: RankedQueue, tableId: string | null): string {
  const back = queue === 'league'
    ? leagueReturnPath(format, tableId)
    : rankedPath(format, tableId, queue);
  return rewardsPath(tableId, true, back);
}

function applyMatchFound(found: LadderMatchFound): void {
  const current = useLadderQueue.getState();
  const format = found.format ?? current.format ?? 'standard';
  const queue = (found.queue as RankedQueue | undefined) ?? current.queue ?? 'open';
  const tableId = found.tableId ?? null;
  warmMatch(found);
  usePlay.setState({
    phase: 'waitingForGame',
    tableId,
    returnPath: matchReturnPath(format, queue, tableId),
  });
  useLadderQueue.setState({
    phase: 'matched',
    format,
    queue,
    matched: found,
    error: null,
  });
  void queryClient.invalidateQueries({ queryKey: ['career', 'ranked'] });
}

function matchToFound(match: LadderMatch, format: string, queue: RankedQueue): LadderMatchFound {
  return {
    tableId: match.tableId,
    gameId: match.gameId,
    format,
    queue,
    opponent: match.opponent,
    podOpponents: match.podOpponents,
    opponentKind: match.opponentKind ?? match.opponent?.opponentKind,
    ghostOwner: match.ghostOwner ?? match.opponent?.ghostOwner,
    warm: match.warm,
  };
}

events.on('LADDER_QUEUE_STATUS', (status) => {
  if (!status) return;
  const current = useLadderQueue.getState();
  if (status.state === 'cancelled') {
    useLadderQueue.getState().reset();
    usePlay.setState({ phase: 'idle', tableId: null });
    return;
  }
  if (status.state === 'searching') {
    useLadderQueue.setState({
      phase: 'searching',
      format: status.format ?? current.format,
      queue: (status.queue as RankedQueue | undefined) ?? current.queue,
      elapsedSecs: status.elapsedSecs ?? current.elapsedSecs,
      waitSecs: status.waitSecs ?? current.waitSecs,
      startedAt: current.startedAt ?? Date.now(),
      error: null,
    });
  }
});

events.on('LADDER_MATCH_FOUND', (found) => {
  if (!found) return;
  applyMatchFound(found);
});

events.on('START_GAME', () => {
  if (useLadderQueue.getState().phase !== 'idle') {
    useLadderQueue.getState().reset();
  }
});

function isMissingQueueRpc(error: unknown): boolean {
  const text = error instanceof Error ? error.message : String(error ?? '');
  return /unknown method|not found|not implemented|ladderQueueJoin/i.test(text);
}

/** Joins the Ranked live matchmaking queue (Human-First with live timer, or Instant Bot with blind Versus reveal). */
export async function joinRankedQueue(input: {
  format: string;
  queue: 'open' | 'bo3' | 'pod';
  deck: WireDeck;
  deckInfo: LadderQueueDeckInfo;
  stakes: string[];
  kicker: string;
  prefs: ResolvedLadderPrefs;
}): Promise<void> {
  const { format, queue, deck, deckInfo, stakes, kicker, prefs } = input;
  const pod = queue === 'pod';
  const waitForHumans = prefs.preferHumans && !pod;
  useEvents.setState({ currentTournamentId: null });
  usePlay.setState({ phase: 'waitingForGame', error: null, deckId: null, returnPath: rankedPath(format, null, queue) });
  useLadderQueue.setState({
    phase: waitForHumans ? 'searching' : 'idle',
    format,
    queue,
    pod,
    waitSecs: 10,
    elapsedSecs: 0,
    startedAt: waitForHumans ? Date.now() : null,
    matched: null,
    deck: deckInfo,
    stakes,
    kicker,
    error: null,
  });

  const options: LadderPlayOptions = {
    preferHumans: waitForHumans,
    fastPacing: prefs.fastPacing,
    pod,
  };

  try {
    let joined;
    try {
      joined = await api.ladderQueueJoin(format, deck, queue, options);
    } catch (error) {
      if (!isMissingQueueRpc(error)) throw error;
      const match = await api.ladderPlay(format, deck, queue, options);
      applyMatchFound(matchToFound(match, format, queue));
      return;
    }

    if (joined?.queued) {
      useLadderQueue.setState((prev) => ({
        ...prev,
        phase: 'searching',
        waitSecs: joined.waitSecs ?? prev.waitSecs,
        startedAt: prev.startedAt ?? Date.now(),
      }));
      return;
    }

    if (joined?.match) {
      applyMatchFound(matchToFound(joined.match, format, queue));
    }
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    usePlay.setState({ phase: 'idle', tableId: null });
    useLadderQueue.setState({ ...IDLE_QUEUE, error: message });
    throw error;
  }
}

/** Joins the League matchmaking queue (Human-First or Instant Bot with blind Versus reveal). */
export async function joinLeagueQueue(input: {
  format: string;
  deckId: string;
  pod: boolean;
  deckInfo: LadderQueueDeckInfo;
  stakes: string[];
  kicker: string;
  prefs: ResolvedLadderPrefs;
}): Promise<void> {
  const { format, deckId, pod, deckInfo, stakes, kicker, prefs } = input;
  const waitForHumans = prefs.preferHumans && !pod;
  useEvents.setState({ currentTournamentId: null });
  usePlay.setState({ phase: 'waitingForGame', error: null, deckId: null, returnPath: leagueReturnPath(format) });
  useLadderQueue.setState({
    phase: waitForHumans ? 'searching' : 'idle',
    format,
    queue: 'league',
    pod,
    waitSecs: 10,
    elapsedSecs: 0,
    startedAt: waitForHumans ? Date.now() : null,
    matched: null,
    deck: deckInfo,
    stakes,
    kicker,
    error: null,
  });

  const options: LadderPlayOptions = {
    preferHumans: waitForHumans,
    fastPacing: prefs.fastPacing,
    pod,
  };

  try {
    let joined;
    try {
      joined = await api.ladderQueueJoin(format, deckId, 'league', options);
    } catch (error) {
      if (!isMissingQueueRpc(error)) throw error;
      const match = await api.leaguePlay(format, deckId, pod, options);
      applyMatchFound(matchToFound(match, format, 'league'));
      return;
    }

    if (joined?.queued) {
      useLadderQueue.setState((prev) => ({
        ...prev,
        phase: 'searching',
        waitSecs: joined.waitSecs ?? prev.waitSecs,
        startedAt: prev.startedAt ?? Date.now(),
      }));
      return;
    }

    if (joined?.match) {
      applyMatchFound(matchToFound(joined.match, format, 'league'));
    }
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    usePlay.setState({ phase: 'idle', tableId: null });
    useLadderQueue.setState({ ...IDLE_QUEUE, error: message });
    throw error;
  }
}

/** Cancels an active Ranked / League queue search. */
export async function cancelLadderQueue(): Promise<void> {
  useLadderQueue.getState().reset();
  usePlay.setState({ phase: 'idle', tableId: null });
  await api.ladderQueueCancel().catch(() => false);
}

/** Starts a ranked game; leaving it shows Career's rewards, then the ranked screen with the result. */
export async function playRanked(format: string, deck: WireDeck, queue: 'open' | 'bo3' | 'pod' = 'open', options?: LadderPlayOptions): Promise<void> {
  useEvents.setState({ currentTournamentId: null });
  usePlay.setState({ phase: 'waitingForGame', error: null, deckId: null, returnPath: rankedPath(format, null, queue) });
  warmDeck(deck);
  try {
    const match = await api.ladderPlay(format, deck, queue, options);
    warmMatch(match);
    const tableId = match?.tableId ?? null;
    usePlay.setState({ tableId, returnPath: rewardsPath(tableId, true, rankedPath(format, tableId, queue)) });
  } catch (error) {
    usePlay.setState({ phase: 'idle', tableId: null });
    throw error;
  } finally {
    void queryClient.invalidateQueries({ queryKey: ['career', 'ranked'] });
  }
}

/** Finds the active ranked game id from LadderState or open local game sessions (#617). */
export function findActiveRankedGameId(state: LadderState | null | undefined): string | null {
  if (!state?.playing) return null;
  if (state.playingGameId) return state.playingGameId;
  const { sessions, tables } = useGames.getState();
  const openPlay = Object.entries(sessions).filter(([, session]) => {
    const s = session.getState();
    return s.mode === 'play' && !s.gameOver;
  });
  if (state.playingTableId) {
    const byTable = openPlay.find(([id]) => tables[id]?.tableId === state.playingTableId);
    if (byTable) return byTable[0];
  }
  return openPlay.length === 1 ? openPlay[0][0] : null;
}

/** Re-opens (or switches back to) an active ranked/league game and returns its route path (#617). */
export async function resumeRankedGame(gameId: string, tableId: string | null | undefined, returnPath: string): Promise<string> {
  usePlay.setState({ tableId: tableId ?? null, returnPath });
  const existing = useGames.getState().sessions[gameId];
  if (existing && (existing.getState().gameOver || existing.getState().resyncing)) {
    useGames.getState().forget(gameId);
  }
  if (!useGames.getState().sessions[gameId]) {
    useGames.getState().open(gameId, null, 'play', {
      tableId: tableId ?? null,
      parentTableId: null,
    });
    await api.gameJoin(gameId);
  }
  return `/game/${gameId}`;
}

/** Concedes/abandons an in-progress ranked or league game so the player is never stuck (#617). */
export async function concedeRankedGame(state: LadderState): Promise<void> {
  const gameId = findActiveRankedGameId(state);
  if (gameId) {
    if (useGames.getState().sessions[gameId]) {
      useGames.getState().close(gameId);
    } else {
      await api.matchQuit(gameId);
    }
  } else if (state.playingTableId) {
    const roomId = useSession.getState().roomId;
    if (roomId) await api.roomLeaveTableOrTournament(roomId, state.playingTableId);
  }
  const refresh = () => {
    void queryClient.invalidateQueries({ queryKey: ['career', 'ranked'] });
    void queryClient.invalidateQueries({ queryKey: ['career', 'state'] });
  };
  refresh();
  setTimeout(refresh, 450);
}

/**
 * The end of a season (#434), shown once per format and queue: the season's best rank, where the new one starts, and
 * what its end paid (coins, capsule tokens, League packs, mythic wildcards). Remembered in this browser only.
 */
export function useSeasonEnd(state: LadderState | undefined) {
  const t = useT();
  const last = state?.lastSeason;
  const format = state?.format ?? '';
  const queue = state?.queue ?? 'open';
  useEffect(() => {
    if (!last || last.season == null || !format) return;
    const key = seasonSeenKey(format, queue, last.season);
    try {
      if (localStorage.getItem(key)) return;
      localStorage.setItem(key, '1');
    } catch {
      return;
    }
    const pay = [
      last.coins ? t('career.coins', { count: last.coins }) : null,
      last.tokens ? t('career.ranked.tokens', { count: last.tokens }) : null,
      last.packs ? t('career.season.packs', { count: last.packs }) : null,
      last.mythicWildcards ? t('career.season.mythic', { count: last.mythicWildcards }) : null,
    ].filter(Boolean).join(' · ');
    useCeremonies.getState().show([{
      id: key,
      kicker: t('career.season.over', { n: last.season + 1 }),
      title: t('career.season.best', { rank: last.peakLabel ?? '' }),
      text: [t('career.season.placed', { n: last.season + 2, rank: last.placedLabel ?? '' }), pay].filter(Boolean).join(' '),
      crest: { name: last.peakRank ?? 'bronze', colors: 'C' },
      cue: 'unlock',
    }]);
  }, [last, format, queue, t]);
}
