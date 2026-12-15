import { create } from 'zustand';
import { addRule, clearRules, removeRule, type AutoRule, type AutoRuleKind } from '../../core/game/autoAnswer';

/**
 * The standing answers the player set in each game, as the client remembers them. The server keeps the real ones
 * for the game's lifetime; this list exists to show them in the match UI and Settings and reset them.
 */
interface AutoAnswersState {
  rules: AutoRule[];
  /** games answering the trigger order by themselves ("Order automatically") until the triggers are on the stack */
  autoOrdering: Record<string, boolean>;
  remember(rule: AutoRule): void;
  forgetOne(gameId: string, kind: AutoRuleKind, label: string): void;
  forget(gameId: string, kind: AutoRuleKind): void;
  forgetGame(gameId: string): void;
  setAutoOrdering(gameId: string, on: boolean): void;
}

export const useAutoAnswers = create<AutoAnswersState>((set) => ({
  rules: [],
  autoOrdering: {},
  remember: (rule) => set((state) => ({ rules: addRule(state.rules, rule) })),
  forgetOne: (gameId, kind, label) => set((state) => ({ rules: removeRule(state.rules, gameId, kind, label) })),
  forget: (gameId, kind) => set((state) => ({ rules: clearRules(state.rules, gameId, kind) })),
  forgetGame: (gameId) => set((state) => {
    const autoOrdering = { ...state.autoOrdering };
    delete autoOrdering[gameId];
    return { rules: state.rules.filter((rule) => rule.gameId !== gameId), autoOrdering };
  }),
  setAutoOrdering: (gameId, on) => set((state) => (
    !!state.autoOrdering[gameId] === on ? state : { autoOrdering: { ...state.autoOrdering, [gameId]: on } }
  )),
}));
