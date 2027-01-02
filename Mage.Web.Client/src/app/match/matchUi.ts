import { create } from 'zustand';
import type { CardView } from '../../protocol/generated/views';
import type { DieRoll } from '../../core/game/dieRoll';

/** Local, per-match UI state: what is hovered, held or open. Game state lives in the GameSession. */
interface MatchUiState {
  /** card shown large next to the pointer */
  /** `anchor`: the hovered element, when it isn't the card's own (a card named in the game log) */
  zoom: { card: CardView; x: number; y: number; sleeve?: string; anchor?: Element } | null;
  /** pointer position in stage coordinates (for the targeting arrow) */
  pointer: { x: number; y: number } | null;
  /** source of the current targeting arrow, in stage coordinates */
  arrowFrom: { x: number; y: number } | null;
  /** a hand card being dragged toward the battlefield */
  dragging: string | null;
  /** a creature being dragged onto an attacker to block it, and the attacker under the pointer */
  blockDrag: { blockerId: string; attackerId: string | null } | null;
  /** zone viewer (graveyard, exile...); `note` a line under the title, `counts` copies per card id */
  viewer: { title: string; cards: CardView[]; note?: string; counts?: Record<string, number> } | null;
  /** the player whose dungeon is laid out room by room (DungeonViewer) */
  dungeonOf: string | null;
  logOpen: boolean;
  logScope: 'all' | 'recent';
  /** card opened in the detail view (right click); the id keeps it live as the game changes */
  detail: { id: string; card: CardView } | null;
  /** the permanent a hovered stack ability comes from, marked on the table (#227) */
  sourceHover: string | null;
  /** the permanent the open prompt is asked for (its ability is resolving), marked on the table (#227) */
  promptSource: string | null;
  /** defender id hovered on a seat plate, seat name, or combat breakdown: isolates attack arrows aimed at them */
  hoveredDefender: string | null;
  /** stack object id currently hovered: shows its target arrows instead of only the top of the stack */
  hoveredStackId: string | null;
  /** most recent die roll shown in DieRollBanner (#486) */
  dieRoll: { key: number; roll: DieRoll; sourceCard: CardView | null } | null;
  /** most recent Archenemy scheme set in motion, shown in SchemeBanner and prompt context (#716) */
  activeScheme: { key: number; name: string; text: string } | null;
  setZoom(zoom: MatchUiState['zoom']): void;
  setPointer(pointer: MatchUiState['pointer']): void;
  setArrowFrom(point: MatchUiState['arrowFrom']): void;
  setDragging(id: string | null): void;
  setBlockDrag(blockDrag: MatchUiState['blockDrag']): void;
  openViewer(viewer: MatchUiState['viewer']): void;
  openDungeon(playerId: string | null): void;
  toggleLog(open?: boolean, scope?: 'all' | 'recent'): void;
  setLogScope(scope: 'all' | 'recent'): void;
  openDetail(detail: MatchUiState['detail']): void;
  setSourceHover(id: string | null): void;
  setHoveredDefender(id: string | null): void;
  setHoveredStackId(id: string | null): void;
  setDieRoll(dieRoll: MatchUiState['dieRoll']): void;
  setActiveScheme(activeScheme: MatchUiState['activeScheme']): void;
}

export const useMatchUi = create<MatchUiState>((set) => ({
  zoom: null,
  pointer: null,
  arrowFrom: null,
  dragging: null,
  blockDrag: null,
  viewer: null,
  dungeonOf: null,
  logOpen: false,
  logScope: 'all',
  detail: null,
  sourceHover: null,
  promptSource: null,
  hoveredDefender: null,
  hoveredStackId: null,
  dieRoll: null,
  activeScheme: null,
  setZoom: (zoom) => set({ zoom }),
  setPointer: (pointer) => set({ pointer }),
  setArrowFrom: (arrowFrom) => set({ arrowFrom }),
  setDragging: (dragging) => set({ dragging }),
  setBlockDrag: (blockDrag) => set({ blockDrag }),
  openViewer: (viewer) => set({ viewer }),
  openDungeon: (dungeonOf) => set({ dungeonOf }),
  toggleLog: (open, scope) => set((state) => ({
    logOpen: open ?? !state.logOpen,
    logScope: scope ?? state.logScope,
  })),
  setLogScope: (logScope) => set({ logScope }),
  // the zoomed copy would sit on top of the detail view
  openDetail: (detail) => set({ detail, zoom: null }),
  setSourceHover: (sourceHover) => set({ sourceHover }),
  setHoveredDefender: (hoveredDefender) => set({ hoveredDefender }),
  setHoveredStackId: (hoveredStackId) => set({ hoveredStackId }),
  setDieRoll: (dieRoll) => set({ dieRoll }),
  setActiveScheme: (activeScheme) => set({ activeScheme }),
}));
