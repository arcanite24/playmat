import { useQuery } from '@tanstack/react-query';
import { appendEvents, EMPTY_TIMELINE, type ReplayTimeline } from '../../core/replay/timeline';
import { reviewGame, type Review } from '../../core/review/review';
import { api, rpc } from '../connection';

/** Match ReplayScreen's smaller page size so large snapshots do not blow RPC frame/timeout limits (#695). */
const PAGE_SIZE = 40;
/** Logs-only pages skip giant GameView snapshots, so the server caps them at 5000 lines per call. */
const LOGS_ONLY_PAGE_SIZE = 5000;

export interface LoadTimelineOptions {
  pageSize?: number;
  logsOnly?: boolean;
  signal?: AbortSignal;
  timeoutMs?: number;
}

function withTimeout<T>(promise: Promise<T>, timeoutMs: number | undefined, signal?: AbortSignal): Promise<T> {
  if (!timeoutMs && !signal) return promise;
  if (signal?.aborted) return Promise.reject(new Error('Aborted'));
  let timer: ReturnType<typeof setTimeout> | undefined;
  const gate = new Promise<never>((_, reject) => {
    if (timeoutMs) timer = setTimeout(() => reject(new Error('Request timed out.')), timeoutMs);
    signal?.addEventListener('abort', () => reject(new Error('Aborted')), { once: true });
  });
  return Promise.race([promise, gate]).finally(() => clearTimeout(timer));
}

/** the whole recorded game; null when the server has no replay of it (yet) */
export async function loadTimeline(gameId: string, options: LoadTimelineOptions = {}): Promise<ReplayTimeline | null> {
  const { logsOnly, signal, timeoutMs } = options;
  const pageSize = options.pageSize ?? (logsOnly ? LOGS_ONLY_PAGE_SIZE : PAGE_SIZE);
  let current = EMPTY_TIMELINE;
  for (;;) {
    const req = logsOnly
      ? (rpc as { call: (m: string, ...a: unknown[]) => Promise<Awaited<ReturnType<typeof api.replayPage>>> }).call('replayPage', gameId, current.read, pageSize, true)
      : api.replayPage(gameId, current.read, pageSize);
    const page = await withTimeout(req, timeoutMs, signal);
    if (!page) return current.frames.length || current.logs.length ? current : null;
    current = appendEvents(current, page.events ?? []);
    if (!page.events?.length || current.read >= (page.total ?? 0)) return current;
  }
}

/** a finished game's review, read from its replay; the replay may take a moment to close after the game ends */
export function useGameReview(gameId: string, me: string | null, enabled = true) {
  return useQuery<Review | null>({
    queryKey: ['review', gameId, me],
    enabled: enabled && !!gameId && !!me,
    staleTime: Infinity,
    retry: 3,
    retryDelay: 1500,
    queryFn: async () => {
      const timeline = await loadTimeline(gameId);
      if (!timeline) throw new Error('The replay of this game isn\'t ready yet.');
      return reviewGame(timeline.frames, me!);
    },
  });
}
