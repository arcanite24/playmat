import { describe, expect, test } from 'vitest';
import { isWasmTrapError, resetBrowserAiWorker, useBrowserAi } from './browserAiManager';

describe('browserAiManager WASM trap recovery', () => {
  test('detects WASM unreachable and bounds traps', () => {
    expect(isWasmTrapError(new Error('RuntimeError: unreachable'))).toBe(true);
    expect(isWasmTrapError(new Error('memory access out of bounds'))).toBe(true);
    expect(isWasmTrapError(new Error('table index is out of bounds'))).toBe(true);
    expect(isWasmTrapError(new Error('Browser AI worker crashed'))).toBe(true);
    expect(isWasmTrapError(new Error('Network timeout'))).toBe(false);
  });

  test('resetBrowserAiWorker clears loaded model keys cleanly', () => {
    useBrowserAi.setState({ loadedKeys: ['m1:q8_0', 'm2:f16'] });
    resetBrowserAiWorker(new Error('RuntimeError: unreachable'));
    expect(useBrowserAi.getState().loadedKeys).toEqual([]);
  });
});
