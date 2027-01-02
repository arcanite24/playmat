import { keywordMarks } from '../../core/game/keywords';
import type { CardView, GameView, PermanentView, PlayerView } from '../../protocol/generated/views';

/**
 * Pure layout model of the board: which permanents go in which row, how lands and tokens stack,
 * and where each player sits. The stage renders it; nothing here touches the DOM.
 */

export interface PermanentGroup {
  /** stable key: the first permanent's physical card (see cardKey) */
  key: string;
  /** the permanent drawn on top; the others peek out behind it */
  lead: PermanentView;
  members: PermanentView[];
  /** auras and equipment attached to the lead, drawn tucked behind it */
  attachments: PermanentView[];
}

export interface PlayerBoard {
  player: PlayerView;
  isMe: boolean;
  /** creatures, planeswalkers and battles: the row facing the opponent */
  front: PermanentGroup[];
  /** lands first, then other non-creature permanents: the row near the player */
  back: PermanentGroup[];
}

export interface BoardModel {
  me: PlayerBoard | null;
  opponents: PlayerBoard[];
  /** players by id, for targeting and arrows */
  players: Map<string, PlayerView>;
}

const FRONT_TYPES = new Set(['CREATURE', 'PLANESWALKER', 'BATTLE']);

function isFront(permanent: PermanentView): boolean {
  return (permanent.cardTypes ?? []).some((type) => FRONT_TYPES.has(type));
}

function isLand(permanent: PermanentView): boolean {
  return (permanent.cardTypes ?? []).includes('LAND') && !isFront(permanent);
}

/**
 * Permanents look the same when a player could not tell them apart at a glance. Tapped state is left out on
 * purpose: tapping one land of a stack turns it in place instead of splitting the stack and reshuffling the row.
 * (A pile of more than MAX_STACKS stacks hides most of its cards, so it does split: see pileState.)
 */
function stackSignature(permanent: PermanentView): string | null {
  const counters = (permanent.counters ?? []).length;
  const attached = (permanent.attachments ?? []).length;
  if (counters > 0 || attached > 0 || (permanent.damage ?? 0) > 0) return null;
  // only lands and tokens stack; creatures stay individually visible
  if (!isLand(permanent) && !permanent.isToken) return null;
  return [
    permanent.name,
    permanent.expansionSetCode,
    permanent.isToken ? 'token' : 'card',
    permanent.power ?? '',
    permanent.toughness ?? '',
  ].join('|');
}

const MAX_STACK = 4;
/** More identical permanents than this many full stacks hold are drawn as one pile with a number. */
const MAX_STACKS = 4;
/** Up to this many creatures in a player's front row unstack completely while mapping blockers (#599). */
export const MAX_UNSTACK_COMBAT = 20;

export interface BuildBoardOptions {
  /** Lay out front-row creature tokens individually (when <= MAX_UNSTACK_COMBAT) so blockers and attackers are easy to map. */
  unstackCombat?: boolean;
  /** Blockers, and the attackers they block: each is somebody's in particular, so they stay out of the one pile. */
  paired?: ReadonlySet<string>;
  /** Each attacker, and the player or permanent it attacks. */
  attacking?: ReadonlyMap<string, string>;
}

/**
 * What a pile's members share beyond their stack signature. They aren't all on show, so whatever a player may want one
 * of them for keeps it out of the others' pile: tapped, what it attacks, whether it can attack yet, what it can do.
 */
function pileState(permanent: PermanentView, attacking: ReadonlyMap<string, string> | undefined): string {
  const marks = keywordMarks(permanent).map((mark) => `${mark.name}${mark.gained ? '+' : ''}`);
  // (the server's flag ignores haste, and lands and Treasures have it too)
  const waits = !!permanent.summoningSickness && (permanent.cardTypes ?? []).includes('CREATURE')
    && !marks.some((mark) => mark.startsWith('Haste'));
  // (a rule may name an object by its id, its own for one)
  const rules = (permanent.rules ?? []).map((rule) => rule.replace(/\s*\[[^\]]*\]/g, ''));
  return JSON.stringify([!!permanent.tapped, attacking?.get(permanent.id!) ?? null, waits, marks, rules]);
}

/** The piles of one kind with the ones still free first: the next one to pick stays about where the last one was. */
function freePilesFirst(groups: PermanentGroup[], kinds: Map<PermanentGroup, string>, attacking: ReadonlyMap<string, string> | undefined): PermanentGroup[] {
  const busy = (group: PermanentGroup) => !!group.lead.tapped || !!attacking?.has(group.lead.id!);
  const queues = new Map<string, PermanentGroup[]>();
  for (const [group, kind] of kinds) queues.set(kind, [...(queues.get(kind) ?? []), group]);
  for (const [kind, piles] of queues) queues.set(kind, [...piles.filter((pile) => !busy(pile)), ...piles.filter(busy)]);
  return groups.map((group) => (kinds.has(group) ? queues.get(kinds.get(group)!)!.shift()! : group));
}

function groupRow(permanents: PermanentView[], attachmentsByHost: Map<string, PermanentView[]>, unstack = false, { paired, attacking }: BuildBoardOptions = {}): PermanentGroup[] {
  const groups: PermanentGroup[] = [];
  const bySignature = new Map<string, PermanentGroup>();
  const copies = new Map<string, number>();
  const pileKinds = new Map<PermanentGroup, string>();
  for (const permanent of unstack ? [] : permanents) {
    const signature = stackSignature(permanent);
    if (signature) copies.set(signature, (copies.get(signature) ?? 0) + 1);
  }
  for (const permanent of permanents) {
    const kind = unstack ? null : stackSignature(permanent);
    const pile = !!kind && copies.get(kind)! > MAX_STACK * MAX_STACKS && !paired?.has(permanent.id!);
    const signature = pile ? `${kind}|${pileState(permanent, attacking)}` : kind;
    const existing = signature ? bySignature.get(signature) : undefined;
    if (existing && (pile || existing.members.length < MAX_STACK)) {
      existing.members.push(permanent);
      continue;
    }
    const group: PermanentGroup = {
      // a pile stays the same one as its first card leaves it
      key: pile ? `pile:${signature}` : cardKey(permanent),
      lead: permanent,
      members: [permanent],
      attachments: attachmentsByHost.get(permanent.id!) ?? [],
    };
    groups.push(group);
    if (signature) bySignature.set(signature, group);
    if (pile) pileKinds.set(group, kind);
  }
  // a land stack shows its untapped lands first and the tapped ones after, so what's open is easy to count
  for (const group of groups) {
    if (group.members.length > 1 && isLand(group.lead)) group.members = splitOpenFirst(group.members);
  }
  return freePilesFirst(groups, pileKinds, attacking);
}

/** How many of a group's cards are drawn: a pile shows as many as a full stack, and its number says the rest. */
export function drawnCount(group: PermanentGroup): number {
  return Math.min(group.members.length, MAX_STACK);
}

/** Untapped first, then tapped, each in arrival order. */
export function splitOpenFirst(members: PermanentView[]): PermanentView[] {
  return [...members.filter((member) => !member.tapped), ...members.filter((member) => member.tapped)];
}

/** What a stack's badge counts: its cards, and for a land stack with any tapped, the untapped ones; null for a single card. */
export function stackBadge(group: PermanentGroup): { count: number; open?: number } | null {
  const count = group.members.length;
  if (count < 2) return null;
  const open = group.members.filter((member) => !member.tapped).length;
  return isLand(group.lead) && open < count ? { count, open } : { count };
}

/**
 * Board rows keep the order in which permanents arrived (the server's order), so nothing reshuffles
 * when a new permanent enters; lands are pulled to the left of the back row.
 */
export function buildPlayerBoard(player: PlayerView, isMe: boolean, options: BuildBoardOptions = {}): PlayerBoard {
  const permanents = Object.values(player.battlefield ?? {});
  const ids = new Set(permanents.map((permanent) => permanent.id));
  const attachmentsByHost = new Map<string, PermanentView[]>();
  const standalone: PermanentView[] = [];
  for (const permanent of permanents) {
    // attachments on permanents of the same player are tucked behind the host
    if (permanent.attachedTo && permanent.attachedToPermanent && ids.has(permanent.attachedTo)) {
      const list = attachmentsByHost.get(permanent.attachedTo) ?? [];
      list.push(permanent);
      attachmentsByHost.set(permanent.attachedTo, list);
    } else {
      standalone.push(permanent);
    }
  }

  const front = standalone.filter(isFront);
  const lands = standalone.filter((permanent) => !isFront(permanent) && isLand(permanent));
  const others = standalone.filter((permanent) => !isFront(permanent) && !isLand(permanent));
  const unstackFront = Boolean(options.unstackCombat && front.length <= MAX_UNSTACK_COMBAT);
  return {
    player,
    isMe,
    front: groupRow(front, attachmentsByHost, unstackFront, options),
    back: [...groupRow(lands, attachmentsByHost, false, options), ...groupRow(others, attachmentsByHost, false, options)],
  };
}

/**
 * The opponents in the order their turns come after `meIndex`'s, for seating clockwise: the next player sits on our
 * left. The server lists players in table order and plays the turns the other way round (XMage's "A -> D -> C -> B"),
 * so the player whose turn follows ours is the one listed just before us.
 */
export function turnOrderAfter<T>(players: readonly T[], meIndex: number): T[] {
  const count = players.length;
  const seated: T[] = [];
  for (let step = 1; step < count; step++) seated.push(players[(((meIndex - step) % count) + count) % count]);
  return seated;
}

/** The local player sits at the bottom; opponents across, clockwise: left to right in turn order starting after us. */
export function buildBoard(view: GameView | null | undefined, myPlayerId: string | null, boardOptions: BuildBoardOptions = {}): BoardModel {
  const paired = new Set<string>();
  const attacking = new Map<string, string>();
  for (const group of view?.combat ?? []) {
    const blockers = Object.keys(group.blockers ?? {});
    const attackers = Object.keys(group.attackers ?? {});
    for (const id of attackers) attacking.set(id, group.defenderId ?? '');
    if (blockers.length > 0) for (const id of [...blockers, ...attackers]) paired.add(id);
  }
  const options = { ...boardOptions, paired, attacking };
  const players = view?.players ?? [];
  const meIndex = players.findIndex((player) => player.playerId === myPlayerId);
  const me = meIndex >= 0 ? players[meIndex] : null;
  const bottom = me ?? players[0] ?? null;
  // watching: whoever is listed first takes the bottom seat, the rest sit round from them
  const opponents = players.length > 0 ? turnOrderAfter(players, Math.max(meIndex, 0)) : [];
  return {
    me: bottom ? buildPlayerBoard(bottom, !!me, options) : null,
    opponents: opponents.map((player) => buildPlayerBoard(player, false, options)),
    players: new Map(players.map((player) => [player.playerId!, player])),
  };
}

/** The physical card behind a view: stable from hand to stack to battlefield to graveyard. */
export function cardKey(card: Pick<CardView, 'id' | 'cardId'>): string {
  return card.cardId ?? card.id ?? '';
}

/**
 * React keys for a zone's cards: the physical card where it is unique, so an element keeps its identity (and its
 * flight) when the server gives the card a new object id; the object id for copies that share a card.
 */
export function zoneKeys(cards: readonly Pick<CardView, 'id' | 'cardId'>[]): string[] {
  const used = new Set<string>();
  return cards.map((card) => {
    const physical = cardKey(card);
    const key = used.has(physical) ? `${physical}:${card.id ?? ''}` : physical;
    used.add(key);
    return key;
  });
}

/** Offset between members of a stack, as a share of card width: wider once some are tapped or while mapping blockers. */
export function stackOffsetRatio(group: PermanentGroup, spread = false): number {
  if (spread) return 0.42;
  return group.members.some((member) => member.tapped) ? 0.3 : 0.12;
}

const CARD_RATIO = 88 / 63;
/** Attachments fan sideways; the host sits only one step below their shared top edge. */
export const ATTACHMENT_OFFSET_RATIO = 0.18;
/** space between neighbouring groups, and between wrapped lines, as a share of card width */
const GAP_RATIO = 0.12;
const LINE_GAP_RATIO = 0.08;
/** below this card width (stage px) a crowded row overlaps its cards instead of shrinking them further */
export const ROW_FLOOR = 36;
/** the most lines one row wraps into */
const MAX_LINES = 4;

/** A group's footprint in card widths: tapped cards take their height in width; stacks and attachments fan out. */
export function groupUnits(group: PermanentGroup, spread = false): { width: number; height: number } {
  const anyTapped = group.members.some((member) => member.tapped);
  return {
    width: (anyTapped ? CARD_RATIO : 1) + (drawnCount(group) - 1) * stackOffsetRatio(group, spread) + group.attachments.length * ATTACHMENT_OFFSET_RATIO,
    height: CARD_RATIO + (group.attachments.length > 0 ? ATTACHMENT_OFFSET_RATIO : 0),
  };
}

/** How a row lays out its groups: the card width, the space between groups (negative: they overlap) and the lines. */
export interface RowFit {
  cardWidth: number;
  /** stage px between neighbouring groups; negative when a crowded row overlaps them */
  gap: number;
  /** stage px between wrapped lines */
  lineGap: number;
  /** indexes of the groups that start a new line (none: one line) */
  breaks: number[];
}

/** Greedy line breaking at a card width, as a wrapping flex row would; null when the lines don't fit the height. */
function wrapAt(units: { width: number; height: number }[], cardWidth: number, available: number, height: number): number[] | null {
  const gap = cardWidth * GAP_RATIO;
  const breaks: number[] = [];
  let lineWidth = 0;
  let lineHeight = 0;
  let total = 0;
  for (let i = 0; i < units.length; i++) {
    const slot = units[i].width * cardWidth;
    if (slot > available) return null;
    if (i > 0 && lineWidth + gap + slot > available) {
      breaks.push(i);
      total += lineHeight + cardWidth * LINE_GAP_RATIO;
      lineWidth = slot;
      lineHeight = units[i].height * cardWidth;
    } else {
      lineWidth += (i > 0 ? gap : 0) + slot;
      lineHeight = Math.max(lineHeight, units[i].height * cardWidth);
    }
  }
  if (breaks.length >= MAX_LINES) return null;
  return total + lineHeight <= height ? breaks : null;
}

/**
 * Fits a row's groups into its box (stage px) without ever drawing outside it. One line of cards up to `ideal` wide
 * while they stay at least `min`; a crowded row then wraps into more lines of smaller cards; past `ROW_FLOOR` the
 * cards overlap, fanned like a hand, so a huge board still stays inside its own seat.
 */
export function fitRow(groups: PermanentGroup[], available: number, height: number, ideal: number, min: number, spread = false): RowFit {
  const oneLine = (cardWidth: number): RowFit => ({ cardWidth, gap: cardWidth * GAP_RATIO, lineGap: 0, breaks: [] });
  if (groups.length === 0) return oneLine(ideal);
  const units = groups.map((group) => groupUnits(group, spread));
  const heightUnits = Math.max(...units.map((unit) => unit.height));
  const widthUnits = units.reduce((sum, unit) => sum + unit.width, 0) + (groups.length - 1) * GAP_RATIO;
  const single = Math.min(ideal, available / widthUnits, height / heightUnits);
  if (single >= min) return oneLine(single);

  // wrapping: the widest card at which the greedy lines fit the row's height
  let best: { cardWidth: number; breaks: number[] } | null = null;
  let low = ROW_FLOOR;
  let high = Math.min(ideal, height / heightUnits);
  for (let i = 0; i < 24 && high - low > 0.25; i++) {
    const mid = (low + high) / 2;
    const breaks = wrapAt(units, mid, available, height);
    if (breaks) {
      best = { cardWidth: mid, breaks };
      low = mid;
    } else {
      high = mid;
    }
  }
  if (!best) {
    const breaks = wrapAt(units, ROW_FLOOR, available, height);
    if (breaks) best = { cardWidth: ROW_FLOOR, breaks };
  }
  if (best && best.cardWidth > single) {
    const { cardWidth, breaks } = best;
    return { cardWidth, gap: cardWidth * GAP_RATIO, lineGap: breaks.length > 0 ? cardWidth * LINE_GAP_RATIO : 0, breaks };
  }
  if (single >= ROW_FLOOR) return oneLine(single);

  // overlapping: as many lines of floor-sized cards as the height holds, split evenly, each squeezed to fit
  const cardWidth = ROW_FLOOR;
  const tallest = Math.max(...units.map((unit) => unit.height)) * cardWidth;
  const lineGap = cardWidth * LINE_GAP_RATIO;
  const lines = Math.max(1, Math.min(MAX_LINES, groups.length, Math.floor((height + lineGap) / (tallest + lineGap))));
  const target = widthUnits / lines;
  const breaks: number[] = [];
  let running = 0;
  for (let i = 0; i < units.length; i++) {
    if (i > 0 && breaks.length < lines - 1 && running + units[i].width / 2 > target * (breaks.length + 1)) breaks.push(i);
    running += units[i].width + GAP_RATIO;
  }
  let gap = cardWidth * GAP_RATIO;
  const starts = [0, ...breaks, units.length];
  for (let line = 0; line + 1 < starts.length; line++) {
    const count = starts[line + 1] - starts[line];
    if (count < 2) continue;
    const slots = units.slice(starts[line], starts[line + 1]).reduce((sum, unit) => sum + unit.width * cardWidth, 0);
    gap = Math.min(gap, (available - slots) / (count - 1));
  }
  return { cardWidth, gap, lineGap: breaks.length > 0 ? lineGap : 0, breaks };
}
