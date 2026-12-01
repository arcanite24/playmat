import type { CardView, GameView, PlayerView } from '../../protocol/generated/views';

/**
 * Commander bookkeeping read from the game view. The server keeps it as info lines on the commander card's rules text
 * (CommanderInfoWatcher): "<b>Commander</b> 2 times played from the command zone." and
 * "<b>Commander</b> did 7 combat damage to player Ana.", on the card wherever it is.
 */

export interface CommanderDamage {
  /** the damaged player's name, as the server writes it */
  playerName: string;
  amount: number;
}

export interface CommanderFacts {
  /** times cast from the command zone */
  casts: number;
  /** the extra generic mana the next cast from the command zone costs (two per earlier cast) */
  tax: number;
  damage: CommanderDamage[];
}

/** Combat damage from one commander that makes a player lose (rule 903.10a). */
export const COMMANDER_DAMAGE_LETHAL = 21;

const TAG = /<[^>]*>/g;
// Oathbreaker games name the line after the kind of commander
const KIND = String.raw`(?:Commander|Oathbreaker|Signature Spell)`;
const LINE = new RegExp(`^${KIND}\\b`, 'i');
const CASTS = new RegExp(String.raw`^${KIND}\s+(\d+)\s+times?\s+played from the command zone`, 'i');
const DAMAGE = new RegExp(String.raw`^${KIND}\s+did\s+(\d+)\s+combat damage to player\s+(.+?)\.?$`, 'i');

function plain(line: string): string {
  return line.replace(TAG, '').replace(/\s+/g, ' ').trim();
}

/** The commander lines of a card's rules text, or null for a card that isn't anyone's commander. */
export function commanderFacts(card: Pick<CardView, 'rules'> | null | undefined): CommanderFacts | null {
  let commander = false;
  let casts = 0;
  // a card can carry an older CardState line ahead of a newer Permanent line; keep the highest total per player
  const byPlayer = new Map<string, number>();
  for (const line of card?.rules ?? []) {
    const text = plain(line);
    if (!LINE.test(text)) continue;
    commander = true;
    const cast = CASTS.exec(text);
    if (cast) casts = Math.max(casts, Number(cast[1]));
    const hit = DAMAGE.exec(text);
    if (hit) {
      const playerName = hit[2].trim();
      const amount = Number(hit[1]);
      byPlayer.set(playerName, Math.max(byPlayer.get(playerName) ?? 0, amount));
    }
  }
  const damage: CommanderDamage[] = [...byPlayer.entries()].map(([playerName, amount]) => ({ playerName, amount }));
  return commander ? { casts, tax: casts * 2, damage } : null;
}

export type CommanderZone = 'command' | 'battlefield' | 'graveyard' | 'exile' | 'stack' | 'hand';

export interface CommanderStatus extends CommanderFacts {
  /** the card's object id where it is now (clickable when it can be cast from the command zone) */
  id: string;
  name: string;
  ownerId: string;
  zone: CommanderZone;
  card: CardView;
}

/** Merge two damage lists, keeping the highest combat damage per damaged player. */
function mergeDamage(a: readonly CommanderDamage[], b: readonly CommanderDamage[]): CommanderDamage[] {
  const byPlayer = new Map<string, number>();
  for (const entry of a) byPlayer.set(entry.playerName, Math.max(byPlayer.get(entry.playerName) ?? 0, entry.amount));
  for (const entry of b) byPlayer.set(entry.playerName, Math.max(byPlayer.get(entry.playerName) ?? 0, entry.amount));
  return [...byPlayer.entries()].map(([playerName, amount]) => ({ playerName, amount }));
}

/** Every player's commanders, wherever they are on the visible board, by owner. */
export function commandersByPlayer(view: GameView | null | undefined): Map<string, CommanderStatus[]> {
  const result = new Map<string, CommanderStatus[]>();
  // a commander can be on anyone's side of the table (stolen), on the stack, in shared exile zones, or in your hand
  const battlefield = (view?.players ?? []).flatMap((player) => Object.values(player.battlefield ?? {}));
  const stack = Object.values(view?.stack ?? {});
  const sharedExile = (view?.exiles ?? []).flatMap((zone) => Object.values(zone ?? {}));
  const myHand = Object.values(view?.myHand ?? {});
  for (const player of view?.players ?? []) {
    const ownerId = player.playerId!;
    const found: CommanderStatus[] = [];
    const seen = new Map<string, CommanderStatus>();
    const add = (card: CardView | undefined, zone: CommanderZone) => {
      if (!card) return;
      const facts = commanderFacts(card);
      // the command zone lists commanders as such even before their info lines arrive
      const isCommander = facts !== null || (zone === 'command' && card.mageObjectType === 'COMMANDER');
      const key = card.name ?? card.id ?? '';
      if (!isCommander) return;
      const existing = seen.get(key);
      if (existing) {
        if (facts) {
          existing.casts = Math.max(existing.casts, facts.casts);
          existing.tax = existing.casts * 2;
          existing.damage = mergeDamage(existing.damage, facts.damage);
        }
        return;
      }
      const status: CommanderStatus = { ...(facts ?? { casts: 0, tax: 0, damage: [] }), id: card.id!, name: card.name ?? 'Commander', ownerId, zone, card };
      seen.set(key, status);
      found.push(status);
    };
    const isOwnedBy = (card: CardView) => (card.ownerId ?? card.controllerId) === ownerId;
    for (const card of (player.commandList ?? []) as CardView[]) add(card, 'command');
    for (const permanent of battlefield) {
      if (isOwnedBy(permanent)) add(permanent, 'battlefield');
    }
    for (const card of stack) {
      if (isOwnedBy(card)) add(card, 'stack');
    }
    if (ownerId === view?.myPlayerId) {
      for (const card of myHand) add(card, 'hand');
    }
    for (const card of Object.values(player.graveyard ?? {})) add(card, 'graveyard');
    for (const card of Object.values(player.exile ?? {})) add(card, 'exile');
    for (const card of sharedExile) {
      if (isOwnedBy(card)) add(card, 'exile');
    }
    if (found.length > 0) result.set(ownerId, found);
  }
  return result;
}

/** Remembered commander combat damage across views, keyed by `${ownerId}:${commanderName}` (never resets mid-game). */
export interface RememberedCommanderDamage {
  name: string;
  ownerId: string;
  damage: ReadonlyMap<string, number>;
}

export type CommanderDamageMemory = ReadonlyMap<string, RememberedCommanderDamage>;

export const NO_COMMANDER_DAMAGE_MEMORY: CommanderDamageMemory = new Map();

/**
 * Keeps the highest combat damage seen from each commander to each player across views, so damage stays visible even
 * when a commander moves to a hidden zone (an opponent's hand, a library) or momentarily loses its rules lines.
 */
export function rememberCommanderDamage(
  previous: CommanderDamageMemory,
  commanders: Map<string, CommanderStatus[]>,
): CommanderDamageMemory {
  let changed = false;
  const next = new Map(previous);
  for (const list of commanders.values()) {
    for (const commander of list) {
      if (commander.damage.length === 0) continue;
      const key = `${commander.ownerId}:${commander.name}`;
      const existing = next.get(key);
      let updatedDamage: Map<string, number> | null = null;
      for (const entry of commander.damage) {
        if (entry.amount <= 0) continue;
        const prev = existing?.damage.get(entry.playerName) ?? 0;
        if (entry.amount > prev) {
          if (!updatedDamage) updatedDamage = new Map(existing?.damage ?? []);
          updatedDamage.set(entry.playerName, entry.amount);
        }
      }
      if (updatedDamage) {
        changed = true;
        next.set(key, { name: commander.name, ownerId: commander.ownerId, damage: updatedDamage });
      }
    }
  }
  return changed ? next : previous;
}

/** Commander damage a player has taken, by commander, most first (only commanders that hit them). */
export function commanderDamageTo(
  player: PlayerView,
  commanders: Map<string, CommanderStatus[]>,
  memory: CommanderDamageMemory = NO_COMMANDER_DAMAGE_MEMORY,
): { commander: Pick<CommanderStatus, 'name' | 'ownerId'>; amount: number }[] {
  const name = plain(player.name ?? '');
  const byCommander = new Map<string, { commander: Pick<CommanderStatus, 'name' | 'ownerId'>; amount: number }>();
  const record = (commander: Pick<CommanderStatus, 'name' | 'ownerId'>, amount: number) => {
    if (amount <= 0) return;
    const key = `${commander.ownerId}:${commander.name}`;
    const existing = byCommander.get(key);
    if (!existing || amount > existing.amount) byCommander.set(key, { commander, amount });
  };
  for (const remembered of memory.values()) {
    const amount = remembered.damage.get(name) ?? 0;
    if (amount > 0) record({ name: remembered.name, ownerId: remembered.ownerId }, amount);
  }
  for (const list of commanders.values()) {
    for (const commander of list) {
      const hit = commander.damage.find((entry) => entry.playerName === name);
      if (hit && hit.amount > 0) record(commander, hit.amount);
    }
  }
  return [...byCommander.values()].sort((a, b) => b.amount - a.amount);
}
