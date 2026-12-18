import { create } from 'zustand';
import { api } from '../connection';
import { useDecks, META_PREFIX, RANDOM_META_PREFIX } from './decks';
import { useEvents } from './events';
import { warmDeck } from '../ui/imageCache';
import { useSession } from './session';
import { readJson, writeJson } from './persist';
import { toWire } from '../decks/deckModel';
import type { DeckCardLists as WireDeck, GameTypeView, ServerState } from '../../protocol/generated/views';
import { queryClient } from '../queries';
import { seatableAiType } from '../screens/aiSetup';
import type { DeckCardLists } from '../../core/decks/types';
import { formatRules, gameTypesFor, isVariantFormat, type FormatRules } from '../../core/decks/formats';
import { ALL_META_TIERS, type MetaTier } from '../../core/decks/metaDecks';
import { notify } from './toasts';
import { useCoach } from './coach';
import { t } from '../i18n';
import { loadCareerMessages } from '../solo/careerMessages';
import { adaptiveFormatFor, adaptiveSkill, looksCommander, opponentSource, tableMarkArgs, type OpponentSource } from '../solo/freePlay';
import type { ModelQuant } from '../../core/ai/catalog';

/** the smallest deck worth a game (limited size; constructed formats are checked by the server) */
export const MIN_DECK_SIZE = 40;
const FREEFORM = 'Constructed - Freeform';
const FREEFORM_COMMANDER = 'Variant Magic - Freeform Commander';

type PlayPhase = 'idle' | 'starting' | 'waitingForGame';

export type AiType = 'COMPUTER_MAD' | 'COMPUTER_MONTE_CARLO';
type AiSource = 'server' | 'browser';

/** Where a random AI deck comes from: the starter decks (a format game's own decks first), or every deck there is. */
export type RandomPool = 'starters' | 'every';

export interface AiOptions {
  /** server AI strength, 1-10 */
  skill: number;
  /**
   * the AI's deck: a deck id from the roster (saved, starter:<file> or a format deck, meta:<file>), null for a random
   * pick, or another source (ghost:<code>, mirror; see solo/freePlay)
   */
  opponentDeckId: string | null;
  /** a pod's other AI seats, in order: a deck id from the roster (as `opponentDeckId`), or null for a random pick */
  podDeckIds: (string | null)[];
  /** random picks: starter decks, or 'every': starters, format decks and the player's own decks of the right kind */
  randomPool: RandomPool;
  /** which meta-deck power tiers random AI picks may draw from (#383); unchecking 'meta' avoids competitive combo lists */
  poolTiers: MetaTier[];
  /** optional format whitelist for random AI format decks (#383); empty means any format matching the game */
  poolFormats: string[];
  /** deck ids (starter:..., meta:..., or saved ids) explicitly excluded from random AI picks (#383) */
  excludedDeckIds: string[];
  /** the name of a ghost deck picked for the AI, for the setup summary */
  opponentLabel: string | null;
  /** the AI's skill follows the player's results (S049) instead of `skill` */
  adaptive: boolean;
  aiType: AiType;
  /** games needed to win the match: 1 (best of one) or 2 (best of three) */
  winsNeeded: 1 | 2;
  /** null: the format's own (20, or 40 in Commander) */
  startingLife: 20 | 30 | 40 | null;
  /** mulligans that cost no card: 0 (standard), 1, or `FREE_MULLIGANS_ALL` (none costs a card) */
  freeMulligans: number;
  /**
   * 'deck': the game is played in the deck's format, and the server holds both decks to it;
   * 'casual': anything goes (Freeform, or Freeform Commander for a commander deck)
   */
  rules: 'casual' | 'deck';
  /** AI players at the table: one is a duel, more is a free-for-all pod */
  opponents: 1 | 2 | 3;
  /** Where the AI runs: on the server or locally in this browser with Mana@Home neural models */
  aiSource: AiSource;
  /** Selected versioned browser neural model id (e.g. 'grand-artificer-v1') */
  browserModelId: string;
  /** Selected weight precision for browser neural model */
  browserQuant: ModelQuant;
  /** MCTS thinking depth (iterations per decision) for browser neural AI */
  browserIters: number;
}

const AI_OPTIONS_KEY = 'playmat.aiOptions';

export const DEFAULT_AI_OPTIONS: AiOptions = {
  skill: 4,
  opponentDeckId: null,
  podDeckIds: [],
  randomPool: 'starters',
  poolTiers: [...ALL_META_TIERS],
  poolFormats: [],
  excludedDeckIds: [],
  opponentLabel: null,
  adaptive: false,
  aiType: 'COMPUTER_MAD',
  winsNeeded: 1,
  startingLife: null,
  freeMulligans: 0,
  rules: 'casual',
  opponents: 1,
  aiSource: 'server',
  browserModelId: 'spellweaver-v1',
  browserQuant: 'q8_0',
  browserIters: 128,
};

/** One game's changes to the saved AI setup; `practice` is a goldfish game against an AI that only has lands. */
type PlayOverrides = Partial<AiOptions> & { practice?: boolean; guided?: boolean };

/**
 * The goldfish's deck: lands only, so it never casts anything and your deck plays against an empty board. A commander
 * game needs a commander; it gets a vanilla six-drop it will rarely reach.
 */
export function goldfishDeck(commander: boolean): DeckCardLists {
  return commander
    ? { name: 'Goldfish', cards: [{ cardName: 'Island', amount: 99 }], sideboard: [{ cardName: 'Sivitri Scarzam', amount: 1 }] }
    : { name: 'Goldfish', cards: [{ cardName: 'Plains', amount: 60 }], sideboard: [] };
}

interface PlayState {
  phase: PlayPhase;
  error: string | null;
  tableId: string | null;
  /** the deck of the latest game against the AI (for its sleeve and for playing again) */
  deckId: string | null;
  /** non-human opponent seat names -> deck names for the latest solo game (#416 fallback) */
  opponentDecks: Record<string, string>;
  lastOptions: PlayOverrides;
  /** where leaving the game goes when it isn't Play (Career matches lead back to Career) */
  returnPath: string | null;
  /** how games against the AI are set up (kept in this browser) */
  aiOptions: AiOptions;
  setAiOptions(patch: Partial<AiOptions>): void;
  playVsAi(deckId: string, options?: PlayOverrides): Promise<void>;
  /** Starts a 100% pure-local offline solo duel against the selected browser neural AI model. */
  playOfflineVsAi(deckId?: string | null): Promise<string | null>;
  cancel(): Promise<void>;
}

/**
 * The first AI seat's deck when it doesn't come from the roster: a ghost deck, or a copy of the player's. Null for a
 * roster deck, starter or format deck (aiDecks picks those).
 */
async function sourceDeck(source: OpponentSource, playerDeck: WireDeck, deckName: string | undefined, commander: boolean): Promise<WireDeck | null> {
  if (source.kind === 'roster') return null;
  if (source.kind === 'mirror') return { ...playerDeck, name: `${deckName || playerDeck.name || ''} (mirror)` };
  await loadCareerMessages();
  const ghost = await api.ghostDeck(source.code).catch(() => null);
  if (!ghost?.deck) throw new Error(t('solo.ghost.notFound', { code: source.code }));
  if (looksCommander(ghost.deck) !== commander) throw new Error(t(commander ? 'solo.ghost.notCommander' : 'solo.ghost.commanderOnly', { name: ghost.name ?? source.code }));
  return { ...ghost.deck, name: ghost.name || ghost.deck.name };
}

/** The game type for a format and a number of seats, among the server's. */
function gameTypeFor(deckType: string, seats: number, available: GameTypeView[]): string {
  const fits = (type: GameTypeView) => (type.minPlayers ?? 2) <= seats && seats <= (type.maxPlayers ?? 2);
  const names = gameTypesFor(deckType, available.filter(fits).map((type) => type.name!).filter(Boolean));
  if (names.length === 0) throw new Error(`The server has no ${formatRules(deckType).label} game for ${seats} players.`);
  return names[0];
}

export function cardCount(cards: DeckCardLists['cards']): number {
  return cards.reduce((sum, card) => sum + card.amount, 0);
}

const withVariantRules = (options: AiOptions, format: string | null | undefined): AiOptions =>
  isVariantFormat(format) ? { ...options, rules: 'deck', adaptive: false, aiSource: 'server' } : options;

const assertPlayableDeck = (deck: DeckCardLists, rules: FormatRules) => {
  const commander = rules.commandZone !== null;
  const size = cardCount(deck.cards) + (commander ? cardCount(deck.sideboard) : 0);
  const needed = commander ? rules.minDeck : MIN_DECK_SIZE;
  if (size < needed) {
    throw new Error(`${deck.name || 'This deck'} has ${size} ${size === 1 ? 'card' : 'cards'}. It needs at least ${needed}; add more in the deck builder.`);
  }
  if (commander && deck.sideboard.length === 0) {
    throw new Error(`${deck.name || 'This deck'} has no commander. Choose one in the deck builder.`);
  }
};

const legalRival = async ({ wire, deckType, label, playerDeck, deckName }: { wire: WireDeck; deckType: string; label: string; playerDeck: WireDeck; deckName: string | undefined }) => {
  const check = await api.deckValidate(deckType, wire).catch(() => null);
  if (check && !check.valid) {
    notify('The AI plays your deck', `${wire.name} isn't legal in ${label}, so the AI plays a copy of yours.`);
    return { ...playerDeck, name: `${deckName} (mirror)` };
  }
  return wire;
};

const loadBrowserModel = async (options: AiOptions) => {
  const [{ DEFAULT_BROWSER_MODELS, findModel }, { useBrowserAi, attachBrowserAiBridge }] = await Promise.all([
    import('../../core/ai/catalog'),
    import('../../core/ai/browserAiManager'),
  ]);
  const { rpc } = await import('../connection');
  attachBrowserAiBridge(rpc, ({ reason }) => {
    notify(
      reason === 'timeout'
        ? 'Browser AI timed out; switched to server AI for the rest of this game.'
        : 'Browser AI unavailable; switched to server AI for the rest of this game.',
      'info',
    );
  });
  const model = findModel(useBrowserAi.getState().catalog, options.browserModelId) ?? DEFAULT_BROWSER_MODELS[1];
  await useBrowserAi.getState().ensureModelLoaded(model.id, options.browserQuant);
  return model;
};

export const usePlay = create<PlayState>((set, get) => ({
  phase: 'idle',
  error: null,
  tableId: null,
  deckId: null,
  opponentDecks: {},
  lastOptions: {},
  returnPath: null,
  aiOptions: { ...DEFAULT_AI_OPTIONS, ...readJson<Partial<AiOptions>>(AI_OPTIONS_KEY, {}) },

  setAiOptions(patch) {
    const aiOptions = { ...get().aiOptions, ...patch };
    writeJson(AI_OPTIONS_KEY, aiOptions);
    set({ aiOptions });
  },

  async playVsAi(deckId, overrides = {}) {
    const { roomId, userName } = useSession.getState();
    if (!roomId) return;
    const { practice = false, guided = false, ...picked } = overrides;
    // the guided first game: the easiest AI with a random starter deck, one game, nothing unusual
    // a format deck for the player (Home's Format deck mode): the format's rules, and the AI takes one of its decks too
    const metaGame = deckId.startsWith(META_PREFIX) || deckId.startsWith(RANDOM_META_PREFIX);
    const chosenOptions: AiOptions = practice || guided
      ? { ...get().aiOptions, rules: 'casual', opponents: 1, aiType: 'COMPUTER_MAD', skill: 1, winsNeeded: 1, startingLife: null, opponentDeckId: null, podDeckIds: [], randomPool: 'starters', adaptive: false }
      : metaGame
        ? { ...get().aiOptions, ...picked, rules: 'deck', opponentDeckId: null, podDeckIds: [] }
        : { ...get().aiOptions, ...picked };
    useCoach.getState().setGuided(guided);
    set({ phase: 'starting', error: null, deckId, opponentDecks: {}, returnPath: null, lastOptions: practice ? { practice } : picked });
    // a game outside any event: leaving it goes back to Play
    useEvents.setState({ currentTournamentId: null });
    try {
      const { deck, meta } = await useDecks.getState().loadForPlay(deckId);
      if (meta && deckId.startsWith(RANDOM_META_PREFIX)) await loadCareerMessages();
      if (meta && deckId.startsWith(RANDOM_META_PREFIX)) notify(t('solo.metaDeck.dealt', { name: meta.name }), t('solo.metaDeck.dealtNote', { format: formatRules(meta.format).label }));
      // both decks' pictures download while the table is set up, before the first card is drawn: nothing either
      // player casts should wait on the network
      warmDeck(deck);
      const options = withVariantRules(chosenOptions, deck.format);
      const rules = formatRules(deck.format);
      const commander = rules.commandZone !== null;
      assertPlayableDeck(deck, rules);
      // a commander deck always plays a commander game; "casual" relaxes the deck rules, not the game
      const deckType = options.rules === 'deck' ? (deck.format || FREEFORM) : commander ? FREEFORM_COMMANDER : FREEFORM;
      const opponents = commander ? options.opponents : 1;
      const seats = opponents + 1;
      const gameType = gameTypeFor(deckType, seats, await api.getGameTypes());
      const playerDeck = toWire(deck);
      const source: OpponentSource = practice ? { kind: 'roster', id: null } : opponentSource(options.opponentDeckId);
      const sourced = practice ? null : await sourceDeck(source, playerDeck, deck.name, commander);
      const format = options.rules === 'deck' ? deckType : null;
      const rivalDecks: WireDeck[] = practice
        ? [toWire(goldfishDeck(commander))]
        : [...(sourced ? [sourced] : []), ...(await (await import('./aiDecks')).aiDecks(
          sourced ? options.podDeckIds : [source.kind === 'roster' ? source.id : null, ...options.podDeckIds],
          opponents - (sourced ? 1 : 0),
          commander,
          {
            format,
            avoid: deckId.startsWith(RANDOM_META_PREFIX) ? (meta?.file ?? null) : null,
            pool: options.randomPool,
            own: deckId,
            poolTiers: options.poolTiers,
            poolFormats: options.poolFormats,
            excludedIds: options.excludedDeckIds,
          },
        )).map(toWire)];
      // the AI's decks download as soon as they are known (one that turns out illegal gives way to a copy of yours)
      rivalDecks.forEach(warmDeck);
      // adaptive: the AI plays at the skill the player's recent results call for
      const adaptiveFormat = !practice && options.adaptive ? adaptiveFormatFor(commander) : null;
      const skill = adaptiveFormat ? adaptiveSkill((await api.soloAdaptive(adaptiveFormat).catch(() => null))?.skill, options.skill) : options.skill;
      const rivals = options.rules === 'deck' ? await Promise.all(rivalDecks.map((wire) => legalRival({ wire, deckType, label: rules.label, playerDeck, deckName: deck.name }))) : rivalDecks;
      // table setup is only needed here; keep it out of the entry chunk
      const { matchOptions } = await import('../../core/game/tableSetup');
      const useBrowserModel = !practice && !guided && !commander && opponents === 1 && options.aiSource === 'browser';
      const browserModel = useBrowserModel ? await loadBrowserModel(options) : null;
      const table = await api.roomCreateTable(roomId, matchOptions({
        name: practice ? `${userName} practice` : browserModel ? `${userName} vs ${browserModel.name}` : `${userName} vs AI`,
        gameType,
        deckType,
        winsNeeded: options.winsNeeded,
        playerTypes: ['HUMAN', ...rivals.map(() => seatableAiType(options.aiType, queryClient.getQueryData<ServerState>(['serverState'])?.playerTypes))],
        advanced: { startingLife: options.startingLife, freeMulligans: options.freeMulligans },
        localAi: browserModel
          ? {
              modelId: browserModel.id,
              quant: options.browserQuant,
              iters: options.browserIters,
              buckets: browserModel.buckets,
            }
          : undefined,
      }));
      // no table: the server doesn't know us any more (the session store sends us to sign in)
      const tableId = table?.tableId;
      if (!tableId) throw new Error('The server did not create the table.');
      set({ tableId });
      // a ghost game reports to the deck's owner (unless the ghost's deck gave way to a mirror); an adaptive one moves
      // the player's rating. A server that can't mark the table still plays the game
      const mark = tableMarkArgs(source.kind === 'ghost' && rivals[0] !== sourced ? { kind: 'roster', id: null } : source, adaptiveFormat);
      if (mark) await api.soloTableMark(tableId, ...mark).catch(() => false);
      if (!await api.roomJoinTable(roomId, tableId, userName, 'HUMAN', 1, playerDeck)) {
        throw new Error(options.rules === 'deck' ? `Your deck isn't legal in ${rules.label}. Fix it in the deck builder${isVariantFormat(deck.format) ? '' : ', or play casual'}.` : 'Your deck was not accepted for this table.');
      }
      const seatedOpponentDecks: Record<string, string> = {};
      for (const [index, rival] of rivals.entries()) {
        const name = practice ? 'Goldfish' : browserModel ? browserModel.name : rivals.length === 1 ? 'AI Opponent' : `AI ${index + 1}`;
        if (!await api.roomJoinTable(roomId, tableId, name, options.aiType, skill, rival)) {
          throw new Error('The AI could not take its seat.');
        }
        const deckName = rival.name?.trim();
        if (deckName) seatedOpponentDecks[name] = deckName;
      }
      set({ phase: 'waitingForGame', opponentDecks: seatedOpponentDecks });
      if (!await api.matchStart(roomId, tableId)) throw new Error('The match could not start.');
    } catch (error) {
      const tableId = get().tableId;
      set({ phase: 'idle', error: error instanceof Error ? error.message : String(error), tableId: null });
      if (tableId && roomId) api.tableRemove(roomId, tableId).catch(() => undefined);
    }
  },

  async playOfflineVsAi(deckId) {
    const options = get().aiOptions;
    const [{ DEFAULT_BROWSER_MODELS, findModel }, { useBrowserAi }, { createOfflineSoloTransport }] = await Promise.all([
      import('../../core/ai/catalog'),
      import('../../core/ai/browserAiManager'),
      import('../../core/ai/offlineSoloTransport'),
    ]);
    const browserAi = useBrowserAi.getState();
    if (!browserAi.initialized) await browserAi.initialize();
    const model = findModel(useBrowserAi.getState().catalog, options.browserModelId) ?? DEFAULT_BROWSER_MODELS[0];
    set({ phase: 'starting', error: null, deckId: deckId ?? null, returnPath: '/' });
    try {
      const expandCards = (list: DeckCardLists['cards']): string[] => {
        const out: string[] = [];
        for (const c of list) {
          for (let i = 0; i < c.amount; i++) out.push(c.cardName);
        }
        return out;
      };
      // Built-in engine-verified offline duel decks if no compatible saved deck is picked
      const fallbackRed = [
        ...Array(24).fill('Mountain'),
        ...Array(4).fill('Lightning Bolt'),
        ...Array(4).fill('Shock'),
        ...Array(4).fill('Monastery Swiftspear'),
        ...Array(4).fill('Goblin Guide'),
        ...Array(4).fill('Lava Spike'),
        ...Array(4).fill('Searing Blaze'),
        ...Array(4).fill('Rift Bolt'),
        ...Array(4).fill('Eidolon of the Great Revel'),
        ...Array(4).fill('Skullcrack'),
      ];
      const fallbackGreen = [
        ...Array(24).fill('Forest'),
        ...Array(4).fill('Llanowar Elves'),
        ...Array(4).fill('Elvish Mystic'),
        ...Array(4).fill('Giant Growth'),
        ...Array(4).fill('Leatherback Baloth'),
        ...Array(4).fill('Strangleroot Geist'),
        ...Array(4).fill('Steel Leaf Champion'),
        ...Array(4).fill('Rancor'),
        ...Array(4).fill('Vines of Vastwood'),
        ...Array(4).fill('Aspect of Hydra'),
      ];
      let humanDeck = fallbackRed;
      const aiDeck = fallbackGreen;
      if (deckId) {
        try {
          const { deck } = await useDecks.getState().loadForPlay(deckId);
          const expanded = expandCards(deck.cards);
          if (expanded.length >= MIN_DECK_SIZE && formatRules(deck.format).commandZone === null) {
            humanDeck = expanded;
          }
        } catch {
          // Use fallback deck if saved deck cannot be loaded offline
        }
      }
      const userName = useSession.getState().userName || 'You';
      const gameId = `offline-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 7)}`;
      const seed = Math.floor(Math.random() * 0x7fffffff);
      const handle = await createOfflineSoloTransport(
        {
          gameId,
          seed,
          startingLife: options.startingLife ?? 20,
          freeMulligans: options.freeMulligans,
          humanId: 'local-human',
          humanName: userName,
          humanDeck,
          aiId: 'local-ai',
          aiName: model.name,
          aiDeck,
          modelKey: model.id,
          iters: options.browserIters,
        },
        options.browserQuant,
      );
      const { useGames } = await import('./games');
      useGames.getState().openOffline(handle);
      set({ phase: 'idle', error: null });
      return gameId;
    } catch (error) {
      const msg = error instanceof Error ? error.message : String(error);
      set({ phase: 'idle', error: msg });
      notify('Could not start offline game', msg, 'error');
      return null;
    }
  },

  async cancel() {
    const { roomId } = useSession.getState();
    const tableId = get().tableId;
    set({ phase: 'idle', tableId: null });
    if (roomId && tableId) await api.tableRemove(roomId, tableId).catch(() => undefined);
  },
}));
