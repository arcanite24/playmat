/**
 * Browser AI runtime manager, Zustand store, online `AI_EVAL_REQ` <-> `aiEvalReply` RPC bridge,
 * and 100% pure-local offline solo game bridge.
 */

import { create } from 'zustand';
import {
  DEFAULT_BROWSER_MODELS,
  detectHardware,
  fetchBrowserCatalog,
  findModel,
  resolveVariant,
  type BackendPreference,
  type BrowserModelEntry,
  type HardwareProfile,
  type ModelQuant,
} from './catalog';
import {
  clearAllCachedModels,
  deleteCachedModel,
  downloadModelBundle,
  getCachedModelBytes,
  listCachedModels,
  modelCacheKey,
  type CachedModelMeta,
  type DownloadProgress,
} from './modelStore';
import type { WorkerRequest, WorkerResponse } from './browserAiWorker';
import type { RpcClient, ServerEvent } from '../rpc/RpcClient';

export interface BenchmarkResult {
  modelKey: string;
  iters: number;
  elapsedMs: number;
  evalsPerSec: number;
  msPerEval: number;
  backend: 'webgpu' | 'wasm-simd' | 'wasm';
  webgpuGflops: number | null;
  webgpuAdapter: string | null;
  measuredAt: number;
}

export interface LocalSoloStartInput {
  gameId: string;
  seed: number;
  startingLife: number;
  freeMulligans: number;
  humanId: string;
  humanName: string;
  humanDeck: string[];
  humanPrintings?: string[];
  aiId: string;
  aiName: string;
  aiDeck: string[];
  aiPrintings?: string[];
  modelKey: string;
  iters: number;
  userData?: Record<string, unknown>;
}

export interface ActiveBrowserAiMeta {
  modelId: string;
  modelName: string;
  version: number;
  quant: ModelQuant;
  backend: 'webgpu' | 'wasm-simd' | 'wasm';
  offline: boolean;
}

interface BrowserAiState {
  initialized: boolean;
  hardware: HardwareProfile | null;
  backendPref: BackendPreference;
  activeBackend: 'webgpu' | 'wasm-simd' | 'wasm';
  catalog: BrowserModelEntry[];
  cached: Record<string, CachedModelMeta>;
  downloads: Record<string, DownloadProgress>;
  downloadErrors: Record<string, string>;
  loadedKeys: string[];
  benchmark: BenchmarkResult | null;
  benchmarking: boolean;
  benchmarkError: string | null;
  /** Metadata about the active browser AI opponent (for PlayerPlate badge and fallback toasts). */
  activeMatchAi: ActiveBrowserAiMeta | null;

  initialize(): Promise<void>;
  refreshCatalog(): Promise<void>;
  setBackendPref(pref: BackendPreference): Promise<void>;
  downloadModel(modelId: string, quant?: ModelQuant): Promise<CachedModelMeta | null>;
  cancelDownload(modelId: string, quant?: ModelQuant): void;
  deleteModel(modelId: string, quant: ModelQuant): Promise<void>;
  clearCache(): Promise<void>;
  ensureModelLoaded(modelId: string, quant?: ModelQuant): Promise<string>;
  runBenchmark(modelId?: string, quant?: ModelQuant): Promise<BenchmarkResult | null>;
  setActiveMatchAi(meta: ActiveBrowserAiMeta | null): void;
}

const BACKEND_PREF_KEY = 'playmat.browserAi.backendPref.v1';
const WASM_URL = '/wasm/playmat_browser_ai.wasm';

function readBackendPref(): BackendPreference {
  if (typeof localStorage === 'undefined') return 'auto';
  const raw = localStorage.getItem(BACKEND_PREF_KEY);
  return raw === 'webgpu' || raw === 'cpu' || raw === 'auto' ? raw : 'auto';
}

let worker: Worker | null = null;
let workerReadyPromise: Promise<void> | null = null;
let nextReqId = 1;
const pendingWorker = new Map<number, { resolve: (v: unknown) => void; reject: (e: Error) => void }>();
const activeAborts = new Map<string, AbortController>();

const WASM_TRAP_RE = /unreachable|memory access out of bounds|table index is out of bounds|browser ai worker crashed/i;

/** True when a Browser AI worker error indicates a fatal WASM trap requiring worker reset. */
export function isWasmTrapError(err: unknown): boolean {
  const message = err instanceof Error ? err.message : String(err ?? '');
  return WASM_TRAP_RE.test(message);
}

/** Terminates and clears a poisoned Browser AI worker so subsequent calls start fresh. */
export function resetBrowserAiWorker(reason?: Error): void {
  const err = reason ?? new Error('Browser AI worker reset');
  if (worker) {
    try {
      worker.terminate();
    } catch {
      // ignore terminate errors on already-dead workers
    }
    worker = null;
  }
  workerReadyPromise = null;
  for (const [, p] of pendingWorker) p.reject(err);
  pendingWorker.clear();
  useBrowserAi.setState({ loadedKeys: [] });
}

function ensureWorker(): Worker {
  if (!worker) {
    worker = new Worker(new URL('./browserAiWorker.ts', import.meta.url), { type: 'module' });
    worker.onmessage = (event: MessageEvent<WorkerResponse>) => {
      const msg = event.data;
      const entry = pendingWorker.get(msg.id);
      if (!entry) return;
      pendingWorker.delete(msg.id);
      if (msg.ok) {
        entry.resolve(msg.data);
      } else {
        const err = new Error(msg.error || 'Worker request failed');
        if (isWasmTrapError(err)) {
          resetBrowserAiWorker(err);
        }
        entry.reject(err);
      }
    };
    worker.onerror = (err) => {
      const e = new Error(err.message || 'Browser AI worker crashed');
      resetBrowserAiWorker(e);
    };
  }
  return worker;
}

type WorkerRequestBody = WorkerRequest extends infer U
  ? (U extends WorkerRequest ? Omit<U, 'id'> : never)
  : never;

function callWorker<T>(
  req: WorkerRequestBody,
  transfer?: Transferable[],
): Promise<T> {
  const w = ensureWorker();
  const id = nextReqId++;
  return new Promise<T>((resolve, reject) => {
    pendingWorker.set(id, {
      resolve: resolve as (v: unknown) => void,
      reject,
    });
    w.postMessage({ ...req, id }, transfer ?? []);
  });
}

async function initWorkerIfNeeded(preferWebGpu: boolean): Promise<{ backend: 'webgpu' | 'wasm-simd' | 'wasm' }> {
  if (!workerReadyPromise) {
    workerReadyPromise = callWorker<{ backend: 'webgpu' | 'wasm-simd' | 'wasm' }>({
      type: 'init',
      wasmUrl: WASM_URL,
      preferWebGpu,
    }).then((res) => {
      useBrowserAi.setState({ activeBackend: res.backend });
    }).catch((err) => {
      workerReadyPromise = null;
      throw err;
    });
  }
  await workerReadyPromise;
  return { backend: useBrowserAi.getState().activeBackend };
}

export const useBrowserAi = create<BrowserAiState>((set, get) => ({
  initialized: false,
  hardware: null,
  backendPref: readBackendPref(),
  activeBackend: 'wasm-simd',
  catalog: DEFAULT_BROWSER_MODELS,
  cached: {},
  downloads: {},
  downloadErrors: {},
  loadedKeys: [],
  benchmark: null,
  benchmarking: false,
  benchmarkError: null,
  activeMatchAi: null,

  async initialize() {
    if (get().initialized) return;
    const [hardware, cached, catalog] = await Promise.all([
      detectHardware(),
      listCachedModels(),
      fetchBrowserCatalog(false),
    ]);
    set({
      initialized: true,
      hardware,
      cached,
      catalog,
      activeBackend: hardware.recommendedBackend,
    });
  },

  async refreshCatalog() {
    const catalog = await fetchBrowserCatalog(true);
    set({ catalog });
  },

  async setBackendPref(pref) {
    if (typeof localStorage !== 'undefined') {
      localStorage.setItem(BACKEND_PREF_KEY, pref);
    }
    set({ backendPref: pref });
    if (worker) {
      workerReadyPromise = null;
      await initWorkerIfNeeded(pref !== 'cpu').catch(() => undefined);
    }
  },

  async downloadModel(modelId, quantArg) {
    const model = findModel(get().catalog, modelId);
    if (!model) return null;
    const quant = quantArg ?? model.defaultQuant;
    const variant = resolveVariant(model, quant);
    if (!variant) return null;
    const key = modelCacheKey(model.id, variant.quant);
    if (activeAborts.has(key)) return null;

    const ac = new AbortController();
    activeAborts.set(key, ac);
    set((s) => {
      const errs = { ...s.downloadErrors };
      delete errs[key];
      return {
        downloadErrors: errs,
        downloads: {
          ...s.downloads,
          [key]: {
            key,
            modelId: model.id,
            quant: variant.quant,
            loadedBytes: 0,
            totalBytes: variant.sizeBytes,
            percent: 0,
            stage: 'downloading',
          },
        },
      };
    });

    try {
      const { meta } = await downloadModelBundle(
        model,
        variant.quant,
        (progress) => {
          set((s) => ({ downloads: { ...s.downloads, [key]: progress } }));
        },
        ac.signal,
      );
      set((s) => {
        const downloads = { ...s.downloads };
        delete downloads[key];
        return {
          downloads,
          cached: { ...s.cached, [key]: meta },
        };
      });
      return meta;
    } catch (err) {
      const isAbort = err instanceof DOMException && err.name === 'AbortError';
      set((s) => {
        const downloads = { ...s.downloads };
        delete downloads[key];
        const downloadErrors = { ...s.downloadErrors };
        if (!isAbort) {
          downloadErrors[key] = err instanceof Error ? err.message : String(err);
        }
        return { downloads, downloadErrors };
      });
      return null;
    } finally {
      activeAborts.delete(key);
    }
  },

  cancelDownload(modelId, quantArg) {
    const model = findModel(get().catalog, modelId);
    const quant = quantArg ?? model?.defaultQuant ?? 'q8_0';
    const key = modelCacheKey(modelId, quant);
    activeAborts.get(key)?.abort();
  },

  async deleteModel(modelId, quant) {
    const key = modelCacheKey(modelId, quant);
    await deleteCachedModel(modelId, quant);
    if (worker && get().loadedKeys.includes(key)) {
      await callWorker({ type: 'unregisterModel', modelKey: key }).catch(() => undefined);
    }
    set((s) => {
      const cached = { ...s.cached };
      delete cached[key];
      return {
        cached,
        loadedKeys: s.loadedKeys.filter((k) => k !== key),
      };
    });
  },

  async clearCache() {
    for (const key of get().loadedKeys) {
      if (worker) {
        await callWorker({ type: 'unregisterModel', modelKey: key }).catch(() => undefined);
      }
    }
    await clearAllCachedModels();
    set({ cached: {}, loadedKeys: [] });
  },

  async ensureModelLoaded(modelId, quantArg) {
    const state = get();
    if (!state.initialized) await state.initialize();
    const preferWebGpu = get().backendPref !== 'cpu';
    await initWorkerIfNeeded(preferWebGpu);

    if (modelId === 'builtin') return 'builtin';
    const model = findModel(get().catalog, modelId);
    const quant = quantArg ?? model?.defaultQuant ?? 'q8_0';
    const key = modelCacheKey(modelId, quant);
    if (get().loadedKeys.includes(key)) return key;

    let bytes = await getCachedModelBytes(modelId, quant);
    if (!bytes && model) {
      await get().downloadModel(modelId, quant);
      bytes = await getCachedModelBytes(modelId, quant);
    }
    if (!bytes) {
      // Graceful fallback to embedded builtin model if HF download was cancelled or unavailable offline
      return 'builtin';
    }
    const copy = bytes.slice().buffer;
    await callWorker({ type: 'registerModel', modelKey: key, bytes: copy }, [copy]);
    set((s) => ({
      loadedKeys: s.loadedKeys.includes(key) ? s.loadedKeys : [...s.loadedKeys, key],
    }));
    return key;
  },

  async runBenchmark(modelId, quant) {
    set({ benchmarking: true, benchmarkError: null });
    try {
      const targetId = modelId ?? 'builtin';
      const key = await get().ensureModelLoaded(targetId, quant);
      const res = await callWorker<Omit<BenchmarkResult, 'measuredAt'>>({
        type: 'benchmark',
        modelKey: key,
        iters: 6,
      });
      const result: BenchmarkResult = { ...res, measuredAt: Date.now() };
      set({ benchmark: result, activeBackend: result.backend, benchmarkError: null });
      return result;
    } catch (err) {
      const error = err instanceof Error ? err : new Error(String(err));
      if (isWasmTrapError(error)) {
        resetBrowserAiWorker(error);
      }
      set({
        benchmarkError: isWasmTrapError(error)
          ? 'Browser AI runtime crashed and was reset. Try again.'
          : error.message || 'Benchmark failed',
      });
      return null;
    } finally {
      set({ benchmarking: false });
    }
  },

  setActiveMatchAi(meta) {
    set({ activeMatchAi: meta });
  },
}));

/**
 * Attaches the online `AI_EVAL_REQ` -> `aiEvalReply` RPC bridge to the app's `RpcClient`.
 * Whenever a Rust-hosted Solo or Custom Table requests a neural batch evaluation for this
 * player's Browser AI seat, this bridge evaluates the batch in the Web Worker and replies.
 */
const attachedRpcs = new WeakSet<RpcClient>();

export function handleBrowserAiEvent(
  rpc: RpcClient,
  event: ServerEvent,
  onFallback?: (info: { modelId: string; reason: string }) => void,
): void {
  const method = event.method as string;
  if (method === 'AI_EVAL_FALLBACK') {
    const data = (event.data ?? {}) as { modelId?: string; reason?: string };
    useBrowserAi.setState({ activeMatchAi: null });
    onFallback?.({
      modelId: data.modelId ?? 'browser-ai',
      reason: data.reason ?? 'timeout',
    });
    return;
  }
  if (method !== 'AI_EVAL_REQ') return;
  const gameId = event.objectId;
  const data = (event.data ?? {}) as {
    requestId?: number;
    modelId?: string;
    quant?: ModelQuant;
    needH?: boolean;
    obs?: unknown[];
  };
  const requestId = data.requestId ?? 0;
  const modelId = data.modelId ?? 'builtin';
  const quant = data.quant ?? 'q8_0';
  const needH = Boolean(data.needH);
  const obs = Array.isArray(data.obs) ? data.obs : [];

  void (async () => {
    try {
      const key = await useBrowserAi.getState().ensureModelLoaded(modelId, quant);
      const res = await callWorker<{ outputs: unknown[]; backend: 'webgpu' | 'wasm-simd' | 'wasm' }>({
        type: 'evalBatch',
        modelKey: key,
        needH,
        obs,
      });
      const model = findModel(useBrowserAi.getState().catalog, modelId);
      if (model) {
        useBrowserAi.setState({
          activeMatchAi: {
            modelId: model.id,
            modelName: model.name,
            version: model.version,
            quant,
            backend: res.backend,
            offline: false,
          },
        });
      }
      const rawRpc = rpc as unknown as { call(method: string, params: unknown[]): Promise<unknown> };
      await rawRpc.call('aiEvalReply', [gameId, requestId, res.outputs, null]);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      if (isWasmTrapError(err)) {
        resetBrowserAiWorker(err instanceof Error ? err : new Error(msg));
        useBrowserAi.setState({ activeMatchAi: null });
        onFallback?.({ modelId, reason: 'wasm-trap' });
      }
      const rawRpc = rpc as unknown as { call(method: string, params: unknown[]): Promise<unknown> };
      await rawRpc.call('aiEvalReply', [gameId, requestId, null, msg]).catch(() => undefined);
    }
  })();
}

export function attachBrowserAiBridge(
  rpc: RpcClient,
  onFallback?: (info: { modelId: string; reason: string }) => void,
): () => void {
  if (attachedRpcs.has(rpc)) return () => undefined;
  attachedRpcs.add(rpc);
  return rpc.onEvent((event: ServerEvent) => {
    handleBrowserAiEvent(rpc, event, onFallback);
  });
}

// ---------------------------------------------------------------------------
// 100% Pure-Local Offline Solo Host Bridge
// ---------------------------------------------------------------------------

export async function startOfflineSoloGame(
  input: LocalSoloStartInput,
): Promise<{ gameId: string; chatId: string; modelKey: string }> {
  const key = await useBrowserAi.getState().ensureModelLoaded(input.modelKey);
  const res = await callWorker<{ ok: boolean; gameId: string; chatId: string }>({
    type: 'localStart',
    payload: { ...input, modelKey: key },
  });
  return { gameId: res.gameId, chatId: res.chatId, modelKey: key };
}

export async function sendOfflineSoloCall(
  gameId: string,
  call:
    | { type: 'join' }
    | { type: 'uuid'; value: string | null }
    | { type: 'bool'; value: boolean }
    | { type: 'int'; value: number }
    | { type: 'str'; value: string }
    | { type: 'manaType'; value: string }
    | { type: 'action'; action: string; data?: unknown }
    | { type: 'resync' }
    | { type: 'quit' },
): Promise<{ over: boolean; events: Array<{ objectId: string; method: string; data: unknown }> }> {
  return callWorker({ type: 'localCall', gameId, call });
}

export async function closeOfflineSoloGame(gameId: string): Promise<void> {
  await callWorker({ type: 'localClose', gameId }).catch(() => undefined);
}
