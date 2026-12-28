import { useEffect } from 'react';
import { create } from 'zustand';
import type { CardArt, ServerInfo } from '../../protocol/generated/views';
import { api } from '../connection';
import { queryClient, useServerInfo } from '../queries';
import { useSession } from './session';

/**
 * Players' own card art: a picture an account uploaded for a card, which everyone at the table sees on that player's
 * cards (ui/cardStyles.ts draws it). Lists are asked for by player; the pictures are files at /card-art/<id>.
 */

/** one player's pictures by card name */
export type CardArtByName = Readonly<Record<string, CardArt>>;

interface CardArtState {
  /** by lowercased player name; missing until asked, empty when the player has none */
  players: Record<string, CardArtByName>;
}

export const useCardArt = create<CardArtState>(() => ({ players: {} }));

/** the server answers about this many names at once (CardArtApi.MAX_NAMES) */
const BATCH = 16;
const REFRESH_MS = 60_000;

const keyOf = (name: string | undefined) => name?.trim().toLowerCase() ?? '';

/** counts changes to a player's list, so an answer asked for before one doesn't undo it */
const versions = new Map<string, number>();
const touch = (key: string) => versions.set(key, (versions.get(key) ?? 0) + 1);

function byCard(art: readonly CardArt[] | undefined): CardArtByName {
  return Object.fromEntries((art ?? []).filter((one) => one.card && one.picture).map((one) => [one.card!, one]));
}

function put(players: Record<string, CardArtByName>): void {
  const known = useCardArt.getState().players;
  // the same list again keeps its object, so nothing redraws
  const changed = Object.entries(players).filter(([key, art]) => !known[key] || JSON.stringify(known[key]) !== JSON.stringify(art));
  if (changed.length > 0) useCardArt.setState({ players: { ...known, ...Object.fromEntries(changed) } });
}

/** Asks for these players' card art; a failed ask leaves what is known. */
export async function loadCardArt(names: readonly string[]): Promise<void> {
  const wanted = [...new Map(names.filter((name) => keyOf(name)).map((name) => [keyOf(name), name.trim()]))];
  const session = useSession.getState();
  if (session.phase !== 'signedIn' || queryClient.getQueryData<ServerInfo | null>(['serverInfo'])?.cardArt !== true) return;
  for (let start = 0; start < wanted.length; start += BATCH) {
    const batch = wanted.slice(start, start + BATCH);
    const asked = new Map(batch.map(([key]) => [key, versions.get(key) ?? 0]));
    try {
      const found = await api.cardArtOf(batch.map(([, name]) => name));
      const now = useSession.getState();
      if (now.userName !== session.userName || now.serverUrl !== session.serverUrl) return;
      const answers = new Map((found ?? []).map((player) => [keyOf(player.name), byCard(player.art)]));
      put(Object.fromEntries(batch
        .filter(([key]) => (versions.get(key) ?? 0) === asked.get(key))
        .map(([key]) => [key, answers.get(key) ?? {}])));
    } catch {
      // asked again with the next refresh
    }
  }
}

/** Keeps these players' card art up to date while the caller is on screen. */
export function useWantCardArt(names: readonly (string | undefined)[]): void {
  const offered = useServerInfo().data?.cardArt;
  const on = offered === true;
  const loginCount = useSession((state) => state.loginCount);
  const key = [...new Set(names.map(keyOf))].filter(Boolean).sort().join('\n');
  useEffect(() => {
    // staff turned it off: the pictures go from the cards too
    if (offered === false) useCardArt.setState({ players: {} });
  }, [offered]);
  useEffect(() => {
    if (!on || !key) return;
    const load = () => void loadCardArt(key.split('\n'));
    load();
    const timer = setInterval(load, REFRESH_MS);
    return () => clearInterval(timer);
  }, [on, key, loginCount]);
}

/** The signed-in player's own card art. */
export function useMyCardArt(): CardArtByName | undefined {
  const me = useSession((state) => keyOf(state.userName));
  return useCardArt((state) => state.players[me]);
}

function changeMine(change: (art: Record<string, CardArt>) => void): void {
  const me = keyOf(useSession.getState().userName);
  const art = { ...useCardArt.getState().players[me] };
  change(art);
  touch(me);
  put({ [me]: art });
}

/** Uploads a picture for a card; it shows at once. */
export async function uploadCardArt(card: string, data: string, fullCard: boolean): Promise<void> {
  const kept = await api.cardArtUpload(card, data, fullCard);
  changeMine((art) => { art[kept.card ?? card] = kept; });
}

export async function removeCardArt(card: string): Promise<void> {
  await api.cardArtRemove(card);
  changeMine((art) => { delete art[card]; });
}

/** The Java server's own ports, for a development build without Caddy in front: WebSocket and pictures. */
const JAVA_WS_PORT = '17172';
const JAVA_PICTURES_PORT = '17174';

/**
 * Where a picture is: beside the server the player is signed in to, which is this page's own except in the desktop and
 * phone apps and in development.
 */
export function cardArtUrl(picture: string, serverUrl: string, pageHost = typeof window === 'undefined' ? '' : window.location.host): string {
  const path = `/card-art/${encodeURIComponent(picture)}`;
  try {
    const server = new URL(serverUrl);
    if (server.host === pageHost) return path;
    const host = server.port === JAVA_WS_PORT ? `${server.hostname}:${JAVA_PICTURES_PORT}` : server.host;
    return `${server.protocol === 'wss:' ? 'https:' : 'http:'}//${host}${path}`;
  } catch {
    return path;
  }
}

// another account (or server) starts with nothing known
useSession.subscribe((state, previous) => {
  if (state.userName !== previous.userName || state.serverUrl !== previous.serverUrl) {
    versions.clear();
    useCardArt.setState({ players: {} });
  }
});
