import { consoleReporter, type ErrorReport, type Reporter } from './reporter';

/** What the server's clientReportError takes (see ClientErrors on the server). */
export interface ClientErrorPayload {
  message: string;
  stack?: string;
  source: string;
  path: string;
  userAgent?: string;
  appVersion?: string;
  context?: string;
}

const IGNORED_ERROR_RE = /^(?:script error\.?|resizeobserver loop (?:completed with undelivered notifications|limit exceeded)\.?)$/i;
const IGNORED_EXTENSION_SUBSTRINGS = [
  'window.__firefox__',
  'window.ethereum',
  'chrome-extension://',
  'Failed to connect to MetaMask',
] as const;
const STALE_CHUNK_RE = /importing a module script failed|failed to fetch dynamically imported module|loading chunk \S+ failed|error loading dynamically imported module|'text\/html' is not a valid javascript mime type for module script|unable to preload css for \/assets\//i;
const CHUNK_RELOAD_KEY = 'playmat.chunkReload';
const CHUNK_RELOAD_COOLDOWN_MS = 30_000;

/** External/browser-injected noise that does not originate from Playmat code. */
export function isIgnoredClientError(message: string): boolean {
  const trimmed = message.trim();
  if (IGNORED_ERROR_RE.test(trimmed)) return true;
  const lower = trimmed.toLowerCase();
  return IGNORED_EXTENSION_SUBSTRINGS.some((needle) => lower.includes(needle.toLowerCase()));
}

/** Dynamic import failures caused by a tab running an older bundle after a deploy. */
export function isStaleChunkError(message: string): boolean {
  return STALE_CHUNK_RE.test(message);
}

/**
 * Reloads the page once per cooldown window after a stale-chunk import error so users pick up the new deploy without
 * entering a reload loop when offline or if a chunk is genuinely missing. Returns true when a reload was triggered.
 */
export function recoverStaleChunk(
  storage: Pick<Storage, 'getItem' | 'setItem'> | null | undefined = typeof sessionStorage !== 'undefined' ? sessionStorage : null,
  reload: () => void = () => window.location.reload(),
  now = Date.now(),
): boolean {
  if (!storage) return false;
  try {
    const last = Number(storage.getItem(CHUNK_RELOAD_KEY) ?? 0);
    if (Number.isFinite(last) && last > 0 && now - last < CHUNK_RELOAD_COOLDOWN_MS) return false;
    storage.setItem(CHUNK_RELOAD_KEY, String(now));
  } catch {
    return false;
  }
  reload();
  return true;
}

/**
 * A reporter that also sends each error to the game server (self-hosted crash reporting; nothing goes to third
 * parties). Sending is best effort: offline or refused reports are dropped, and the same message is sent once per
 * minute at most. The page path goes without its query string.
 */
export function serverReporter(
  send: (payload: ClientErrorPayload) => Promise<unknown>,
  environment: { path(): string; userAgent?: string; appVersion?: string; now?(): number; onStaleChunk?(): boolean },
): Reporter {
  const lastSent = new Map<string, number>();
  return (report: ErrorReport) => {
    if (isIgnoredClientError(report.message)) return;
    if (isStaleChunkError(report.message) && environment.onStaleChunk?.()) return;
    consoleReporter(report);
    const now = environment.now?.() ?? Date.now();
    const key = `${report.source}:${report.message}`;
    const last = lastSent.get(key);
    if (last !== undefined && now - last < 60_000) return;
    lastSent.set(key, now);
    if (lastSent.size > 200) lastSent.delete(lastSent.keys().next().value!);
    let context: string | undefined;
    try {
      context = report.context ? JSON.stringify(report.context) : undefined;
    } catch {
      context = undefined;
    }
    const payload: ClientErrorPayload = {
      message: report.message.slice(0, 500),
      stack: report.stack?.slice(0, 4000),
      source: report.source,
      path: environment.path().split(/[?#]/)[0],
      userAgent: environment.userAgent,
      appVersion: environment.appVersion,
      context,
    };
    send(payload).catch(() => undefined);
  };
}
