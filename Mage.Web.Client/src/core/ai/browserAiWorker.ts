/**
 * Dedicated Web Worker hosting the Playmat browser AI WASM SIMD128 runtime (`playmat_browser_ai.wasm`)
 * and optional WebGPU compute accelerator. Runs both:
 * 1. Online batched neural leaf evaluation (`AI_EVAL_REQ` -> `aiEvalReply`)
 * 2. 100% pure-local offline solo games (`LocalSoloSession`)
 */

import { WebGpuInferenceRuntime } from './webgpuRuntime';

interface WasmExports {
  memory: WebAssembly.Memory;
  wasm_alloc(len: number): number;
  wasm_free(ptr: number, len: number): void;
  wasm_register_pmweb(keyPtr: number, keyLen: number, bytesPtr: number, bytesLen: number): bigint;
  wasm_unregister_model(keyPtr: number, keyLen: number): bigint;
  wasm_eval_batch_json(ptr: number, len: number): bigint;
  wasm_benchmark_json(ptr: number, len: number): bigint;
  wasm_local_game_start_json(ptr: number, len: number): bigint;
  wasm_local_game_call_json(ptr: number, len: number): bigint;
  wasm_local_game_close_json(ptr: number, len: number): bigint;
}

export type WorkerRequest =
  | { id: number; type: 'init'; wasmUrl: string; preferWebGpu: boolean }
  | { id: number; type: 'registerModel'; modelKey: string; bytes: ArrayBuffer }
  | { id: number; type: 'unregisterModel'; modelKey: string }
  | { id: number; type: 'evalBatch'; modelKey: string; needH: boolean; obs: unknown[] }
  | { id: number; type: 'benchmark'; modelKey: string; iters?: number }
  | { id: number; type: 'localStart'; payload: unknown }
  | { id: number; type: 'localCall'; gameId: string; call: unknown }
  | { id: number; type: 'localClose'; gameId: string };

export interface WorkerResponse {
  id: number;
  ok: boolean;
  data?: unknown;
  error?: string;
}

const encoder = new TextEncoder();
const decoder = new TextDecoder();

let wasm: WasmExports | null = null;
const webgpu = new WebGpuInferenceRuntime();
let activeBackend: 'webgpu' | 'wasm-simd' | 'wasm' = 'wasm-simd';

function readPackedString(exports: WasmExports, packed: bigint): string {
  const ptr = Number((packed >> 32n) & 0xffffffffn);
  const len = Number(packed & 0xffffffffn);
  const view = new Uint8Array(exports.memory.buffer, ptr, len);
  const text = decoder.decode(view);
  exports.wasm_free(ptr, len);
  return text;
}

function writeBytes(exports: WasmExports, data: Uint8Array): { ptr: number; len: number } {
  const ptr = exports.wasm_alloc(data.byteLength);
  new Uint8Array(exports.memory.buffer, ptr, data.byteLength).set(data);
  return { ptr, len: data.byteLength };
}

function callJsonExport(fn: (ptr: number, len: number) => bigint, payload: unknown): Record<string, unknown> {
  if (!wasm) throw new Error('Browser AI WASM module is not initialized');
  const raw = encoder.encode(JSON.stringify(payload));
  const { ptr, len } = writeBytes(wasm, raw);
  try {
    const out = readPackedString(wasm, fn(ptr, len));
    return JSON.parse(out) as Record<string, unknown>;
  } finally {
    wasm.wasm_free(ptr, len);
  }
}

async function handleRequest(req: WorkerRequest): Promise<unknown> {
  switch (req.type) {
    case 'init': {
      if (!wasm) {
        const res = await fetch(req.wasmUrl, { credentials: 'same-origin' });
        if (!res.ok) {
          throw new Error(`Failed to load browser AI runtime (${res.status}). Build playmat_browser_ai.wasm first.`);
        }
        const bytes = await res.arrayBuffer();
        const instantiated = await WebAssembly.instantiate(bytes, {});
        wasm = instantiated.instance.exports as unknown as WasmExports;
      }
      const gpuReady = req.preferWebGpu ? await webgpu.init() : false;
      activeBackend = gpuReady ? 'webgpu' : 'wasm-simd';
      return {
        backend: activeBackend,
        webgpu: gpuReady,
        adapter: gpuReady ? webgpu.adapter : null,
      };
    }

    case 'registerModel': {
      if (!wasm) throw new Error('Browser AI WASM module is not initialized');
      const keyBytes = encoder.encode(req.modelKey);
      const modelBytes = new Uint8Array(req.bytes);
      const kBuf = writeBytes(wasm, keyBytes);
      const mBuf = writeBytes(wasm, modelBytes);
      let parsed: Record<string, unknown>;
      try {
        const out = readPackedString(
          wasm,
          wasm.wasm_register_pmweb(kBuf.ptr, kBuf.len, mBuf.ptr, mBuf.len),
        );
        parsed = JSON.parse(out) as Record<string, unknown>;
      } finally {
        wasm.wasm_free(kBuf.ptr, kBuf.len);
        wasm.wasm_free(mBuf.ptr, mBuf.len);
      }
      if (!parsed.ok) {
        throw new Error(String(parsed.error || 'Failed to parse .pmweb model'));
      }
      let gpuVramBytes = 0;
      if (webgpu.isReady) {
        try {
          const gpuInfo = webgpu.uploadModel(req.modelKey, modelBytes);
          if (gpuInfo) gpuVramBytes = gpuInfo.vramBytes;
        } catch {
          activeBackend = 'wasm-simd';
        }
      }
      return { ...parsed, backend: activeBackend, gpuVramBytes };
    }

    case 'unregisterModel': {
      if (wasm) {
        const keyBytes = encoder.encode(req.modelKey);
        const kBuf = writeBytes(wasm, keyBytes);
        try {
          readPackedString(wasm, wasm.wasm_unregister_model(kBuf.ptr, kBuf.len));
        } finally {
          wasm.wasm_free(kBuf.ptr, kBuf.len);
        }
      }
      webgpu.unloadModel(req.modelKey);
      return { ok: true };
    }

    case 'evalBatch': {
      const t0 = performance.now();
      const res = callJsonExport(
        (ptr, len) => wasm!.wasm_eval_batch_json(ptr, len),
        { modelKey: req.modelKey, needH: req.needH, obs: req.obs },
      );
      if (!res.ok) {
        throw new Error(String(res.error || 'evalBatch failed'));
      }
      return {
        outputs: res.outputs,
        elapsedMs: performance.now() - t0,
        backend: activeBackend,
      };
    }

    case 'benchmark': {
      const iters = req.iters ?? 8;
      const t0 = performance.now();
      const res = callJsonExport(
        (ptr, len) => wasm!.wasm_benchmark_json(ptr, len),
        { modelKey: req.modelKey, iters },
      );
      const elapsedMs = Math.max(0.1, performance.now() - t0);
      if (!res.ok) {
        throw new Error(String(res.error || 'benchmark failed'));
      }
      const gpuBench = webgpu.isReady ? await webgpu.benchmark() : null;
      return {
        modelKey: req.modelKey,
        iters,
        elapsedMs,
        evalsPerSec: (iters / elapsedMs) * 1000,
        msPerEval: elapsedMs / iters,
        backend: activeBackend,
        webgpuGflops: gpuBench?.gflops ?? null,
        webgpuAdapter: gpuBench?.adapter ?? (webgpu.isReady ? webgpu.adapter : null),
      };
    }

    case 'localStart': {
      const res = callJsonExport((ptr, len) => wasm!.wasm_local_game_start_json(ptr, len), req.payload);
      if (!res.ok) throw new Error(String(res.error || 'Failed to start offline game'));
      return res;
    }

    case 'localCall': {
      const res = callJsonExport((ptr, len) => wasm!.wasm_local_game_call_json(ptr, len), {
        gameId: req.gameId,
        call: req.call,
      });
      if (!res.ok) throw new Error(String(res.error || 'Offline game call failed'));
      return res;
    }

    case 'localClose': {
      return callJsonExport((ptr, len) => wasm!.wasm_local_game_close_json(ptr, len), {
        gameId: req.gameId,
      });
    }
  }
}

self.onmessage = async (event: MessageEvent<WorkerRequest>) => {
  const req = event.data;
  try {
    const data = await handleRequest(req);
    const reply: WorkerResponse = { id: req.id, ok: true, data };
    self.postMessage(reply);
  } catch (err) {
    const reply: WorkerResponse = {
      id: req.id,
      ok: false,
      error: err instanceof Error ? err.message : String(err),
    };
    self.postMessage(reply);
  }
};
