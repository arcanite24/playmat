import type { CardView, GameView, PermanentView } from '../../protocol/generated/views';
import { cleanText } from '../../app/ui/text';
import { isStackAbility } from './cards';
import type { Command } from './interaction';
import { abilityChooserSource, stripMarkup, type Prompt } from './prompt';
import { promptSourceId } from './promptSource';
import { actingPlayerId } from './turnControl';

/**
 * Choices the client makes, or starts, for the player when nothing is really being decided: a menu of one option, a
 * pick among interchangeable objects, and the obvious answers to proliferate.
 */

const MULTI_OR_OPTIONAL_TEXT = /\b(up to|or more|any number|optional)\b/i;
const CONTROL_CHOICE = /^(done|cancel|none|pass)$/i;
const CONFIRM_SINGLE_ABILITY = /\b(?:cycling|channel|foretell|plot|suspend|ninjutsu|bloodrush|evoke|blitz|dash|morph|disguise|prototype|mutate|bestow)\b|\b(?:discard|sacrifice)\b[^.:]*:/i;

function isOnBattlefield(id: string, view: GameView): boolean {
  return (view.players ?? []).some((player) => Boolean(player.battlefield?.[id]));
}

function isHandAbilitySource(prompt: Extract<Prompt, { kind: 'chooseAbility' }>, view: GameView): boolean {
  if (!view.myHand) return false;
  const id = promptSourceId(prompt);
  if (id) return Boolean(view.myHand[id]);
  const name = abilityChooserSource(prompt.text);
  return Boolean(name && Object.values(view.myHand).some((card) => card.name === name));
}

/** The answer to a menu with a single option that must be taken, or null. */
export function singleChoice(prompt: Prompt | null | undefined, view?: GameView | null): Command | null {
  if (prompt?.kind === 'chooseAbility' && prompt.choices.length === 1) {
    // Never auto-pick modal menus ("Choose mode", "Choose one or more", Spree, pawprints) or control buttons
    if (/^choose mode\b/i.test(prompt.text.trim())) return null;
    const choiceText = stripMarkup(prompt.choices[0].text).trim();
    if (CONTROL_CHOICE.test(choiceText)) return null;
    // Never auto-pick cycling, channel, sacrifice/discard-cost, or alternate hand abilities (#610)
    if (CONFIRM_SINGLE_ABILITY.test(choiceText)) return null;
    if (view) {
      const sourceId = promptSourceId(prompt);
      if (sourceId && !isOnBattlefield(sourceId, view)) return null;
      if (isHandAbilitySource(prompt, view)) return null;
    }
    return { type: 'uuid', id: prompt.choices[0].id };
  }
  if (prompt?.kind === 'chooseChoice' && prompt.choice.required) {
    if (MULTI_OR_OPTIONAL_TEXT.test(prompt.text)) return null;
    const keyed = Object.entries(prompt.choice.keyChoices ?? {});
    const values = keyed.length > 0 ? keyed.map(([key]) => key) : prompt.choice.choices ?? [];
    if (values.length === 1 && !CONTROL_CHOICE.test(values[0].trim())) return { type: 'string', value: values[0] };
    // Auto-pick when a replacement-effect order prompt has 2+ identical options (e.g. multiple Echoes of Eternity)
    const isReplacement = !!prompt.choice.specialEnabled || /choose replacement effect/i.test(prompt.choice.message ?? prompt.text);
    if (isReplacement && keyed.length >= 2) {
      const normalized = new Set(keyed.map(([, label]) => cleanText(stripMarkup(label)).toLowerCase()));
      if (normalized.size === 1) return { type: 'string', value: keyed[0][0] };
    }
  }
  return null;
}

/** Permanents that differ in nothing a player would weigh (two untapped Treasure tokens) share a kind. */
export function permanentKind(permanent: PermanentView, controllerId: string | undefined): string {
  return JSON.stringify([
    'permanent',
    controllerId ?? null,
    permanent.name,
    permanent.power ?? null,
    permanent.toughness ?? null,
    !!permanent.tapped,
    !!permanent.summoningSickness,
    permanent.damage ?? 0,
    (permanent.counters ?? []).map((counter) => [counter.name, counter.count]),
    (permanent.attachments ?? []).length,
    permanent.rules ?? [],
  ]);
}

/** Cards off the battlefield are told apart by name and printing; stack abilities include source name and rules text. */
export function cardKind(card: CardView): string {
  if (isStackAbility(card)) {
    const sourceName = card.sourceCard?.name ?? card.name ?? '';
    return JSON.stringify(['ability', sourceName, (card.rules ?? []).join('|')]);
  }
  return JSON.stringify(['card', card.name, card.expansionSetCode ?? null]);
}

/** The kind of each object a prompt can point at, by id; players and stack objects have none. */
function kinds(prompt: Extract<Prompt, { kind: 'target' }>, view: GameView | null | undefined): Map<string, string> {
  const found = new Map<string, string>();
  for (const player of view?.players ?? []) {
    for (const [id, permanent] of Object.entries(player.battlefield ?? {})) found.set(id, permanentKind(permanent, player.playerId));
    for (const zone of [player.graveyard, player.exile]) {
      for (const [id, card] of Object.entries(zone ?? {})) found.set(id, cardKind(card));
    }
  }
  for (const [id, card] of Object.entries(view?.myHand ?? {})) found.set(id, cardKind(card));
  for (const [id, card] of Object.entries(prompt.cards ?? {})) found.set(id, cardKind(card));
  return found;
}

/**
 * The object to choose next when every object still to choose from is the same (sacrifice one of three Treasures,
 * discard from a hand of copies, fetch one of several basic Forests), or null when there's a real choice: different
 * objects, a player or a spell among them, an optional choice, or enough already chosen to stop.
 */
export function identicalPick(prompt: Prompt | null | undefined, view: GameView | null | undefined): string | null {
  if (prompt?.kind !== 'target' || !prompt.required || prompt.doneLabel) return null;
  if (prompt.options.queryType === 'PICK_ABILITY' || (prompt.cards !== null && prompt.options.queryType === undefined && /^Pick triggered ability/i.test(prompt.text))) return null;
  if (prompt.chosen.length > 0 && MULTI_OR_OPTIONAL_TEXT.test(prompt.text)) return null;
  const open = prompt.targets.filter((id) => !prompt.chosen.includes(id));
  // Picking among identical options requires at least two choices; a single remaining option must stay manual
  // (e.g. "choose 1 or more" with 1 left, autoTargetLevel=0, or server feel-bad guards like sacrifice/discard).
  if (open.length < 2) return null;
  const known = kinds(prompt, view);
  const first = known.get(open[0]);
  if (!first || open.some((id) => known.get(id) !== first)) return null;
  return open[0];
}

/** Counters worth more of on your own things, and worth more of on an opponent's. */
const GOOD_COUNTERS = new Set([
  '+1/+1', 'loyalty', 'lore', 'charge', 'oil', 'quest', 'level', 'experience', 'energy', 'shield', 'flying', 'first strike',
  'double strike', 'lifelink', 'deathtouch', 'trample', 'vigilance', 'menace', 'hexproof', 'indestructible', 'reach',
]);
const BAD_COUNTERS = new Set(['-1/-1', 'poison', 'stun']);

function wanted(counters: { name?: string; count?: number }[] | undefined, mine: boolean): boolean {
  const present = (counters ?? []).filter((counter) => (counter.count ?? 0) > 0).map((counter) => (counter.name ?? '').toLowerCase());
  return present.length > 0 && present.every((name) => (mine ? GOOD_COUNTERS : BAD_COUNTERS).has(name));
}

/** Whether a prompt is proliferate's "choose any number of permanents and/or players with counters". */
export function isProliferate(prompt: Prompt | null | undefined): prompt is Extract<Prompt, { kind: 'target' }> {
  return prompt?.kind === 'target' && !prompt.required && /with counters on them/i.test(prompt.text);
}

/**
 * The obvious answers to proliferate: your own permanents and yourself when every counter on them is a good one, and
 * opponents and their permanents when every counter on them is a bad one (poison, -1/-1). Mixed ones stay unticked.
 */
export function proliferatePicks(prompt: Prompt | null | undefined, view: GameView | null | undefined, myId: string | null): string[] {
  if (!isProliferate(prompt) || !myId) return [];
  const picks = new Set<string>();
  for (const player of view?.players ?? []) {
    const mine = player.playerId === myId;
    if (player.playerId && wanted(player.counters, mine)) picks.add(player.playerId);
    for (const [id, permanent] of Object.entries(player.battlefield ?? {})) {
      // a permanent another player controls in my seat's battlefield is still judged by its controller
      const owner = permanent.controllerId ?? player.playerId;
      if (wanted(permanent.counters, owner === myId)) picks.add(id);
    }
  }
  return prompt.targets.filter((id) => picks.has(id));
}

/**
 * All remaining legal targets in a proliferate prompt that are you or permanents you control (excluding ones
 * already chosen), for bulk selection when proliferating repeatedly.
 */
export function proliferateMyTargets(prompt: Prompt | null | undefined, view: GameView | null | undefined, myId: string | null): string[] {
  if (!isProliferate(prompt) || !myId) return [];
  const mine = new Set<string>();
  for (const player of view?.players ?? []) {
    if (player.playerId === myId) mine.add(myId);
    for (const [id, permanent] of Object.entries(player.battlefield ?? {})) {
      if ((permanent.controllerId ?? player.playerId) === myId) mine.add(id);
    }
  }
  const chosen = new Set(prompt.chosen);
  return prompt.targets.filter((id) => mine.has(id) && !chosen.has(id));
}

const OBJECT_ID_RE = /object_id='([^']+)'/;
const OPTIONAL_OR_MULTI_TARGET = /\b(up to|any number|or more|or fewer|two target|three target|four target|each)\b/i;
const ATTACK_OR_BLOCK_PROMPT = /\b(to attack|attacker to block)\b/i;

const HARMFUL_PLAYER_RULES = [
  /\bdeals?\b[^.]*\bdamage to (?:any target|target player|target opponent|that player)\b/i,
  /\b(?:target|that) (?:player|opponent)\b[^.]*\bloses?\b[^.]*\blife\b/i,
  /\b(?:target|that) (?:player|opponent)\b[^.]*\bdiscards?\b/i,
  /\b(?:target|that) (?:player|opponent)\b[^.]*\bsacrifices?\b/i,
  /\b(?:target|that) (?:player|opponent) reveals? their hand\b/i,
  /\blook at target (?:player|opponent)'s hand\b/i,
  /\b(?:target|that) (?:player|opponent) exiles?\b/i,
  /\bexile\b[^.]*\b(?:from )?target (?:player|opponent)'s (?:graveyard|hand|library)\b/i,
  /\b(?:target|that) (?:player|opponent)\b[^.]*\b(?:gets?\b[^.]*\bpoison|skips?\b|can't gain life|can't cast)\b/i,
  /\bcontrol target (?:player|opponent)\b/i,
  /\b(?:destroy|exile|tap)\b[^.]*\btarget (?:player|opponent) controls\b/i,
];

const BENEFICIAL_PLAYER_RULES = [
  /\b(?:target|that) player draws?\b/i,
  /\b(?:target|that) player gains?\b[^.]*\blife\b/i,
  /\bprevent\b[^.]*\bdamage\b[^.]*\b(?:any target|target player)\b/i,
  /\b(?:target|that) player\b[^.]*\b(?:creates?\b|untaps?\b|takes? an extra turn|adds?\s*\{|gets?\s*\{E\}|searches? their library|shuffles? their graveyard into their library)\b/i,
  /\b(?:target|that) player returns?\b[^.]*\bto their (?:hand|battlefield)\b/i,
];

function findSourceCard(prompt: Prompt, view: GameView | null | undefined): CardView | null {
  if (!view) return null;
  const sourceId = promptSourceId(prompt) ?? OBJECT_ID_RE.exec(prompt.message)?.[1] ?? null;
  const stackItems = Object.values(view.stack ?? {});
  if (sourceId) {
    const onStack = view.stack?.[sourceId]
      ?? stackItems.find((item) => (item as CardView & { sourceCard?: CardView }).sourceCard?.id === sourceId);
    if (onStack) return onStack;
    for (const player of view.players ?? []) {
      const hit = player.battlefield?.[sourceId] ?? player.graveyard?.[sourceId] ?? player.exile?.[sourceId];
      if (hit) return hit;
    }
    if (view.myHand?.[sourceId]) return view.myHand[sourceId];
  }
  return stackItems.length > 0 ? stackItems[stackItems.length - 1] : null;
}

/** Strips parenthetical reminder text so keywords do not confuse rules-text classification. */
function cleanRules(card: CardView | null): string {
  if (!card) return '';
  const sourceCard = (card as CardView & { sourceCard?: CardView }).sourceCard;
  const raw = (card.rules?.length ? card.rules : sourceCard?.rules ?? []).map(stripMarkup).join(' ');
  return raw.replace(/\([^)]*\)/g, ' ').replace(/\s+/g, ' ').trim();
}

export type PlayerTargetDirection = 'self' | 'opponent' | null;

/** Classifies whether a player-targeting spell or ability wants yourself or your opponent. */
export function classifyPlayerTargetDirection(
  rulesText: string,
  serverOutcome?: unknown,
  opponentLife?: number,
): PlayerTargetDirection {
  const isPreventDamage = /\bprevent\b[^.]*\bdamage\b/i.test(rulesText);
  const harmful = HARMFUL_PLAYER_RULES.some((re, idx) => (idx === 0 && isPreventDamage ? false : re.test(rulesText)));
  const beneficial = BENEFICIAL_PLAYER_RULES.some((re) => re.test(rulesText));

  // Sign in Blood / Night's Whisper style ("target player draws ... and loses ... life"):
  // leave manual when the opponent is low enough that targeting them could be lethal.
  const drawAndLoseLife = /\b(?:target|that) player draws?\b/i.test(rulesText)
    && /\bloses?\b[^.]*\blife\b/i.test(rulesText);
  if (drawAndLoseLife) {
    return opponentLife !== undefined && opponentLife <= 4 ? null : 'self';
  }

  // Self-mill and library-to-graveyard effects targeting "target player" are often used on yourself (Balustrade Spy,
  // Atrocious Experiment, Scavenger's Talent), so keep them manual even when the server marks the outcome as bad.
  if (/\b(?:target|that) player\b[^.]*(?:\bmills?\b|\bputs? (?:those|the top|cards)[^.]*into their graveyard\b|\breveals? cards from the top of their library\b)/i.test(rulesText)) {
    return null;
  }

  if (serverOutcome === 'good') {
    return harmful && !beneficial ? null : 'self';
  }
  if (serverOutcome === 'bad') {
    return beneficial && !harmful ? null : 'opponent';
  }
  if (harmful && !beneficial) return 'opponent';
  if (beneficial && !harmful) return 'self';
  return null;
}

/**
 * In a 1v1 (two-player) game, when a single-target prompt can only target players, auto-picks the opponent for
 * harmful effects (or "target opponent") and yourself for helpful effects. Returns null whenever the choice is
 * ambiguous, optional, multiplayer, or includes non-player targets.
 */
export function autoPlayerTargetPick(
  prompt: Prompt | null | undefined,
  view: GameView | null | undefined,
  myId: string | null,
): string | null {
  if (prompt?.kind !== 'target' || prompt.cards !== null || !myId) return null;
  if (prompt.marker === 'startingPlayer') return null;
  if (prompt.chosen.length > 0 || prompt.doneLabel !== null) return null;
  if (isProliferate(prompt as Prompt) || ATTACK_OR_BLOCK_PROMPT.test(prompt.text) || OPTIONAL_OR_MULTI_TARGET.test(prompt.text)) {
    return null;
  }
  // Do not auto-target while controlling another player's turn (Mindslaver / Dominion Bracelet)
  const acting = actingPlayerId(view);
  if (acting && acting !== myId) return null;

  const players = view?.players ?? [];
  if (players.length !== 2) return null;
  const opponent = players.find((player) => player.playerId && player.playerId !== myId);
  const opponentId = opponent?.playerId ?? null;
  if (!opponentId) return null;

  const playerIds = new Set([myId, opponentId]);
  if (prompt.targets.length === 0 || !prompt.targets.every((id) => playerIds.has(id))) return null;

  // "target opponent" in 1v1 has only one legal target: the opponent
  if (prompt.targets.length === 1 && prompt.targets[0] === opponentId && /\bopponent\b/i.test(prompt.text)) {
    return opponentId;
  }

  const rules = cleanRules(findSourceCard(prompt, view));
  const direction = classifyPlayerTargetDirection(rules, prompt.options.targetOutcome, opponent?.life);
  if (direction === 'opponent') return prompt.targets.includes(opponentId) ? opponentId : null;
  if (direction === 'self') return prompt.targets.includes(myId) ? myId : null;
  return null;
}
