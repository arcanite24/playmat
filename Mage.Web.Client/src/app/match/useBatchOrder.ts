import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { isTriggerOrderPrompt } from '../../core/game/autoAnswer';
import {
  buildOrderQueue,
  detectCardOrderPrompt,
  resolveNextOrderId,
  type CardOrderKind,
  type CardOrderSpec,
  type OrderQueueItem,
} from '../../core/game/cardOrder';
import type { GameSession, GameSessionState } from '../../core/game/gameSession';
import type { CardView } from '../../protocol/generated/views';

interface PendingBatch {
  kind: CardOrderKind;
  items: OrderQueueItem[];
}

function isInterveningTriggerDecision(prompt: GameSessionState['prompt']): boolean {
  if (!prompt) return false;
  if (prompt.kind === 'target') return !isTriggerOrderPrompt(prompt);
  return prompt.kind === 'chooseAbility'
    || prompt.kind === 'chooseChoice'
    || prompt.kind === 'amount'
    || prompt.kind === 'multiAmount'
    || prompt.kind === 'ask';
}

/**
 * Queues a confirmed card/trigger order and drains the server's sequential one-at-a-time prompts
 * without flashing the dialog for each step. Pauses cleanly for intervening trigger mode/target prompts.
 */
export function useBatchOrder(
  session: GameSession,
  state: GameSessionState,
  activeCards: readonly CardView[] | null,
  enabled: boolean,
): {
  spec: CardOrderSpec | null;
  draining: boolean;
  submit(orderedCards: readonly CardView[]): void;
  cancel(): void;
} {
  const [batch, setBatch] = useState<PendingBatch | null>(null);
  const queueRef = useRef<PendingBatch | null>(null);
  const dispatchedPromptRef = useRef<GameSessionState['prompt']>(null);

  const spec = useMemo(
    () => (enabled ? detectCardOrderPrompt(state.prompt, activeCards) : null),
    [enabled, state.prompt, activeCards],
  );

  // Derive draining purely from the active queue and prompt so effects never need synchronous setState
  const draining = Boolean(
    enabled
    && batch
    && batch.items.length > 0
    && (state.awaitingServer || (spec && spec.kind === batch.kind) || (batch.kind === 'triggers' && !isInterveningTriggerDecision(state.prompt) && state.prompt?.kind === 'target')),
  );

  const cancel = useCallback(() => {
    queueRef.current = null;
    dispatchedPromptRef.current = null;
    setBatch(null);
  }, []);

  const submit = useCallback((orderedCards: readonly CardView[]) => {
    if (!enabled || !spec || state.prompt?.kind !== 'target' || !activeCards) return;
    const items = buildOrderQueue(orderedCards, spec);
    const first = items.shift();
    if (!first) return;
    const id = resolveNextOrderId(first, spec, state.prompt, activeCards);
    if (!id) {
      queueRef.current = null;
      dispatchedPromptRef.current = null;
      setBatch(null);
      return;
    }
    const nextBatch = items.length > 0 ? { kind: spec.kind, items } : null;
    queueRef.current = nextBatch;
    dispatchedPromptRef.current = state.prompt;
    setBatch(nextBatch);
    void session.respond({ type: 'uuid', id }).catch(() => undefined);
  }, [enabled, spec, state.prompt, activeCards, session]);

  useEffect(() => {
    const active = queueRef.current;
    if (!enabled || !active) return;
    if (state.awaitingServer) return;
    const prompt = state.prompt;
    if (prompt && prompt === dispatchedPromptRef.current) return;

    if (spec && spec.kind === active.kind && prompt?.kind === 'target' && activeCards) {
      const next = active.items.shift();
      const id = next ? resolveNextOrderId(next, spec, prompt, activeCards) : null;
      if (id) {
        const remaining = active.items.length > 0 ? { kind: active.kind, items: [...active.items] } : null;
        queueRef.current = remaining;
        dispatchedPromptRef.current = prompt;
        queueMicrotask(() => setBatch(remaining));
        void session.respond({ type: 'uuid', id }).catch(() => undefined);
        return;
      }
      queueRef.current = null;
      dispatchedPromptRef.current = null;
      queueMicrotask(() => setBatch(null));
      return;
    }

    if (active.kind === 'triggers' && isInterveningTriggerDecision(prompt)) {
      return;
    }

    queueRef.current = null;
    dispatchedPromptRef.current = null;
    queueMicrotask(() => setBatch(null));
  }, [enabled, state.prompt, state.awaitingServer, activeCards, spec, session]);

  return { spec, draining, submit, cancel };
}
