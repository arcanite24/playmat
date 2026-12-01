import { useCallback, useEffect, useRef } from 'react';
import type { GameSession, GameSessionState } from '../../core/game/gameSession';

/**
 * Queues a batch of target clicks (for example selecting or sacrificing several tokens from one stack) and sends
 * them one by one as the server answers each prompt. Clears automatically as soon as the target prompt ends.
 */
export function useBatchTarget(session: GameSession, state: GameSessionState, enabled: boolean) {
  const queueRef = useRef<string[]>([]);
  const { interaction, awaitingServer } = state;

  useEffect(() => {
    if (!enabled || interaction.mode !== 'target') {
      queueRef.current = [];
      return;
    }
    if (awaitingServer || queueRef.current.length === 0) return;
    while (queueRef.current.length > 0) {
      const next = queueRef.current.shift()!;
      if (interaction.clickable.has(next)) {
        session.click(next);
        return;
      }
    }
  }, [enabled, interaction, awaitingServer, session]);

  return useCallback(
    (ids: readonly string[]) => {
      if (!enabled || ids.length === 0) return;
      const current = session.getState();
      if (current.interaction.mode !== 'target') return;
      const queued = new Set(queueRef.current);
      for (const id of ids) {
        if (!queued.has(id)) {
          queueRef.current.push(id);
          queued.add(id);
        }
      }
      if (!current.awaitingServer) {
        while (queueRef.current.length > 0) {
          const next = queueRef.current.shift()!;
          if (current.interaction.clickable.has(next)) {
            session.click(next);
            return;
          }
        }
      }
    },
    [enabled, session],
  );
}
