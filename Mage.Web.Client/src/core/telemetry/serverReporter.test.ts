import { describe, expect, test, vi } from 'vitest';
import { isIgnoredClientError, isStaleChunkError, recoverStaleChunk, serverReporter } from './serverReporter';

describe('serverReporter', () => {
  test('sends errors without the query string, once a minute per message', async () => {
    const send = vi.fn(() => Promise.resolve(true));
    let now = 1_000;
    const report = serverReporter(send, { path: () => '/game/1?token=secret#x', appVersion: '1.2', now: () => now });
    vi.spyOn(console, 'error').mockImplementation(() => undefined);

    report({ time: 0, source: 'error', message: 'boom', stack: 'at x', context: { gameId: 'g1' } });
    report({ time: 0, source: 'error', message: 'boom' });
    now += 61_000;
    report({ time: 0, source: 'error', message: 'boom' });

    expect(send).toHaveBeenCalledTimes(2);
    expect(send.mock.calls[0]).toEqual([expect.objectContaining({
      message: 'boom', stack: 'at x', source: 'error', path: '/game/1', appVersion: '1.2', context: '{"gameId":"g1"}',
    })]);
  });

  test('a failed send is ignored', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => undefined);
    const report = serverReporter(() => Promise.reject(new Error('offline')), { path: () => '/' });
    expect(() => report({ time: 0, source: 'manual', message: 'x' })).not.toThrow();
  });

  test('filters browser/extension noise from server reports', () => {
    expect(isIgnoredClientError('Script error.')).toBe(true);
    expect(isIgnoredClientError("undefined is not an object (evaluating 'window.__firefox__.playlistLongPressed_123')")).toBe(true);
    expect(isIgnoredClientError("Can't find variable: __firefox__")).toBe(true);
    expect(isIgnoredClientError('Failed to connect to MetaMask')).toBe(true);
    expect(isIgnoredClientError('Cannot set properties of undefined (setting window.ethereum)')).toBe(true);
    expect(isIgnoredClientError('Error in chrome-extension://abc123/content.js')).toBe(true);
    expect(isIgnoredClientError('ResizeObserver loop completed with undelivered notifications.')).toBe(true);
    expect(isIgnoredClientError('ResizeObserver loop limit exceeded')).toBe(true);
    expect(isIgnoredClientError('TypeError: Cannot read properties of undefined')).toBe(false);

    const send = vi.fn(() => Promise.resolve(true));
    const report = serverReporter(send, { path: () => '/' });
    report({ time: 0, source: 'error', message: 'Script error.' });
    report({ time: 0, source: 'error', message: "undefined is not an object (evaluating 'window.__firefox__.foo')" });
    report({ time: 0, source: 'error', message: 'Failed to connect to MetaMask' });
    report({ time: 0, source: 'error', message: 'Cannot redefine property: window.ethereum' });
    report({ time: 0, source: 'error', message: 'at chrome-extension://abcdef/inject.js:1:1' });
    report({ time: 0, source: 'error', message: 'ResizeObserver loop completed with undelivered notifications.' });
    expect(send).not.toHaveBeenCalled();
  });

  test('recovers once from stale-chunk dynamic import failures with sessionStorage loop guard', () => {
    expect(isStaleChunkError('Importing a module script failed.')).toBe(true);
    expect(isStaleChunkError('Failed to fetch dynamically imported module: https://playmat.deimos.studio/assets/TablesScreen.js')).toBe(true);
    expect(isStaleChunkError('error loading dynamically imported module: https://playmat.deimos.studio/assets/MatchStage.js')).toBe(true);
    expect(isStaleChunkError("Failed to load module script: Expected a JavaScript module script but the server responded with a MIME type of 'text/html' is not a valid JavaScript MIME type for module script.")).toBe(true);
    expect(isStaleChunkError('Unable to preload CSS for /assets/MatchStage-abc123.css')).toBe(true);
    expect(isStaleChunkError('Regular error')).toBe(false);

    const store = new Map<string, string>();
    const storage = {
      getItem: (k: string) => store.get(k) ?? null,
      setItem: (k: string, v: string) => { store.set(k, v); },
    };
    const reload = vi.fn();

    expect(recoverStaleChunk(storage, reload, 10_000)).toBe(true);
    expect(reload).toHaveBeenCalledTimes(1);
    // Second call inside cooldown window does not reload again
    expect(recoverStaleChunk(storage, reload, 20_000)).toBe(false);
    expect(reload).toHaveBeenCalledTimes(1);
    // After cooldown expires, a later deploy can recover
    expect(recoverStaleChunk(storage, reload, 45_000)).toBe(true);
    expect(reload).toHaveBeenCalledTimes(2);

    // Unavailable storage refuses to reload so it can never enter a reload loop
    expect(recoverStaleChunk(null, reload, 100_000)).toBe(false);
    expect(recoverStaleChunk(undefined, reload, 100_000)).toBe(false);
    expect(reload).toHaveBeenCalledTimes(2);

    // Reporter suppresses server send when reload was triggered, reports when guard blocked it
    const send = vi.fn(() => Promise.resolve(true));
    const onStaleChunk = vi.fn(() => true).mockImplementationOnce(() => true).mockImplementationOnce(() => false);
    vi.spyOn(console, 'error').mockImplementation(() => undefined);
    const report = serverReporter(send, { path: () => '/', onStaleChunk });
    report({ time: 0, source: 'unhandledrejection', message: 'Failed to fetch dynamically imported module: /assets/x.js' });
    expect(send).not.toHaveBeenCalled();
    report({ time: 0, source: 'unhandledrejection', message: 'Failed to fetch dynamically imported module: /assets/x.js' });
    expect(send).toHaveBeenCalledTimes(1);
  });
});
