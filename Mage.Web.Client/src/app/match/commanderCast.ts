import type { CardView, GameView } from '../../protocol/generated/views';
import { isStackAbility } from '../../core/game/cards';
import { commanderFacts, commandersByPlayer } from '../../core/game/commander';

export interface CommanderPalette {
  primary: string;
  secondary: string;
  hot: string;
  deep: string;
  label: string;
}

export interface CommanderCastEvent {
  /** unique key for rendering the overlay animation */
  key: string;
  /** stack object or permanent id */
  id: string;
  cardId: string;
  name: string;
  card: CardView;
  ownerId: string;
  casterName: string;
  isMe: boolean;
  /** cast count from the command zone (1 on the first cast) */
  casts: number;
  /** extra commander tax paid/accumulated */
  tax: number;
  palette: CommanderPalette;
  /** optional equipped command-zone frame id */
  commandFrame?: string | null;
}

export interface CommanderLandingEvent {
  id: string;
  name: string;
  palette: CommanderPalette;
}

const COLOR_TOKENS: Record<'white' | 'blue' | 'black' | 'red' | 'green', CommanderPalette> = {
  white: { primary: '#e9cf8d', secondary: '#fff5da', hot: '#fffdf2', deep: '#5c4616', label: 'White' },
  blue: { primary: '#4fb6ff', secondary: '#7dd4ff', hot: '#e6f7ff', deep: '#0e3768', label: 'Blue' },
  black: { primary: '#a36ad1', secondary: '#d094f5', hot: '#f2e4ff', deep: '#240b36', label: 'Black' },
  red: { primary: '#ff6d3a', secondary: '#ffaa47', hot: '#ffebd0', deep: '#6b1a0c', label: 'Red' },
  green: { primary: '#69d478', secondary: '#c9d463', hot: '#e9ffe8', deep: '#174920', label: 'Green' },
};

const COLORLESS_PALETTE: CommanderPalette = {
  primary: '#c2ccd9',
  secondary: '#9c86d6',
  hot: '#f4f7fc',
  deep: '#242a38',
  label: 'Colorless',
};

const MULTICOLOR_PALETTE: CommanderPalette = {
  primary: '#e8c15a',
  secondary: '#8bcbf7',
  hot: '#fff8de',
  deep: '#4d3209',
  label: 'Multicolor',
};

const FRAME_ACCENTS: Record<string, { primary?: string; secondary?: string }> = {
  'cmd-gold-filigree': { primary: '#e8c56b', secondary: '#b8862e' },
  'cmd-phyrexian': { primary: '#c5d6b8', secondary: '#4d6b52' },
  'cmd-ravnica': { primary: '#e6b85c', secondary: '#7e9ed6' },
  'cmd-eldrazi': { primary: '#b993ff', secondary: '#8aa0c2' },
  'cmd-constellation': { primary: '#f0cf85', secondary: '#7ba7ff' },
};

/** Computes a heroic color-identity palette for a commander card, optionally accented by an equipped command frame. */
export function commanderPalette(
  card: Pick<CardView, 'color'> | null | undefined,
  commandFrame?: string | null,
): CommanderPalette {
  const color = card?.color;
  const active: (keyof typeof COLOR_TOKENS)[] = [];
  if (color?.white) active.push('white');
  if (color?.blue) active.push('blue');
  if (color?.black) active.push('black');
  if (color?.red) active.push('red');
  if (color?.green) active.push('green');

  let base: CommanderPalette;
  if (active.length === 0) {
    base = COLORLESS_PALETTE;
  } else if (active.length === 1) {
    base = COLOR_TOKENS[active[0]];
  } else if (active.length === 2) {
    const first = COLOR_TOKENS[active[0]];
    const second = COLOR_TOKENS[active[1]];
    base = {
      primary: first.primary,
      secondary: second.primary,
      hot: '#fff7e0',
      deep: first.deep,
      label: `${first.label} / ${second.label}`,
    };
  } else {
    base = MULTICOLOR_PALETTE;
  }

  const accent = commandFrame ? FRAME_ACCENTS[commandFrame] : undefined;
  if (!accent) return base;
  return {
    ...base,
    primary: accent.primary ?? base.primary,
    secondary: accent.secondary ?? base.secondary,
  };
}

/**
 * Detects newly cast commander spells (entering the stack) and single-tick direct command-zone to battlefield
 * entrances. Suppresses initial board renders so reconnecting or loading a game never replays an entrance.
 */
export function detectCommanderCasts(
  prevView: GameView | null | undefined,
  nextView: GameView | null | undefined,
  myPlayerId: string | null,
  frameForPlayer?: (playerId: string) => string | null | undefined,
): CommanderCastEvent[] {
  if (!prevView || !nextView || (prevView.turn ?? 0) === 0) return [];

  const prevCmds = commandersByPlayer(prevView);
  const nextCmds = commandersByPlayer(nextView);
  const prevStack = prevView.stack ?? {};
  const nextStack = nextView.stack ?? {};
  const players = new Map((nextView.players ?? []).map((p) => [p.playerId ?? '', p.name ?? 'Player']));

  const events: CommanderCastEvent[] = [];
  const seen = new Set<string>();

  const matchesCommander = (ownerId: string, card: CardView) => {
    const list = nextCmds.get(ownerId) ?? prevCmds.get(ownerId) ?? [];
    const byName = card.name ? list.find((entry) => entry.name === card.name) : undefined;
    const byId = card.id ? list.find((entry) => entry.id === card.id || entry.card.id === card.id) : undefined;
    const byCardId = card.cardId ? list.find((entry) => entry.card.cardId === card.cardId || entry.id === card.cardId) : undefined;
    return byId ?? byCardId ?? byName ?? (commanderFacts(card) ? {
      id: card.id ?? '',
      name: card.name ?? 'Commander',
      ownerId,
      zone: 'stack' as const,
      card,
      ...(commanderFacts(card) ?? { casts: 0, tax: 0, damage: [] }),
    } : undefined);
  };

  // 1. Newly cast commander spells on the stack
  for (const [stackId, card] of Object.entries(nextStack)) {
    if (stackId in prevStack) continue;
    if (isStackAbility(card)) continue;
    const ownerId = card.ownerId ?? card.controllerId ?? '';
    const match = matchesCommander(ownerId, card);
    if (!match) continue;
    const dedupe = `${ownerId}:${card.cardId ?? card.name ?? stackId}`;
    if (seen.has(dedupe)) continue;
    seen.add(dedupe);

    const frame = frameForPlayer ? frameForPlayer(ownerId) ?? null : null;
    const casts = Math.max(1, match.casts || 1);
    const tax = Math.max(0, (casts - 1) * 2);
    events.push({
      key: `${stackId}:${nextView.turn ?? 0}:${casts}`,
      id: stackId,
      cardId: card.cardId ?? match.card.cardId ?? stackId,
      name: card.name ?? match.name,
      card,
      ownerId,
      casterName: players.get(ownerId) ?? 'Player',
      isMe: Boolean(myPlayerId && ownerId === myPlayerId),
      casts,
      tax,
      palette: commanderPalette(card, frame),
      commandFrame: frame,
    });
  }

  // 2. Direct single-tick command -> battlefield jumps (in case stack was skipped between updates)
  for (const [ownerId, list] of nextCmds) {
    const beforeList = prevCmds.get(ownerId) ?? [];
    for (const cmd of list) {
      if (cmd.zone !== 'battlefield') continue;
      const before = beforeList.find((item) => item.name === cmd.name);
      if (before?.zone !== 'command') continue;
      const dedupe = `${ownerId}:${cmd.card.cardId ?? cmd.name}`;
      if (seen.has(dedupe)) continue;
      seen.add(dedupe);

      const frame = frameForPlayer ? frameForPlayer(ownerId) ?? null : null;
      const casts = Math.max(1, cmd.casts || 1);
      const tax = Math.max(0, (casts - 1) * 2);
      events.push({
        key: `direct:${cmd.id}:${nextView.turn ?? 0}:${casts}`,
        id: cmd.id,
        cardId: cmd.card.cardId ?? cmd.id,
        name: cmd.name,
        card: cmd.card,
        ownerId,
        casterName: players.get(ownerId) ?? 'Player',
        isMe: Boolean(myPlayerId && ownerId === myPlayerId),
        casts,
        tax,
        palette: commanderPalette(cmd.card, frame),
        commandFrame: frame,
      });
    }
  }

  return events;
}

/**
 * Returns newly entered battlefield permanents that are commanders, so Vfx can give every commander
 * a royal battlefield landing slam regardless of power or mana value.
 */
export function detectCommanderLandings(
  prevView: GameView | null | undefined,
  nextView: GameView | null | undefined,
  frameForPlayer?: (playerId: string) => string | null | undefined,
): CommanderLandingEvent[] {
  if (!prevView || !nextView || (prevView.turn ?? 0) === 0) return [];

  const prevIds = new Set<string>();
  for (const player of prevView.players ?? []) {
    for (const id of Object.keys(player.battlefield ?? {})) prevIds.add(id);
  }

  const nextCmds = commandersByPlayer(nextView);
  const landings: CommanderLandingEvent[] = [];

  for (const player of nextView.players ?? []) {
    for (const [id, permanent] of Object.entries(player.battlefield ?? {})) {
      if (prevIds.has(id)) continue;
      const ownerId = permanent.ownerId ?? permanent.controllerId ?? player.playerId ?? '';
      const list = nextCmds.get(ownerId) ?? [];
      const isCmd = commanderFacts(permanent) !== null
        || list.some((entry) => entry.id === id || (entry.zone === 'battlefield' && entry.name === permanent.name));
      if (!isCmd) continue;
      const frame = frameForPlayer ? frameForPlayer(ownerId) ?? null : null;
      landings.push({
        id,
        name: permanent.name ?? 'Commander',
        palette: commanderPalette(permanent, frame),
      });
    }
  }

  return landings;
}
