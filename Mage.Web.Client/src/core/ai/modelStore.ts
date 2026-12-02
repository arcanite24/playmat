/**
 * Persistent local storage for `.pmweb` browser AI models using OPFS (Origin Private File System)
 * with automatic Cache API fallback, streaming Hugging Face downloads, progress tracking,
 * cancellation, and SHA-256 verification.
 */

import type { BrowserModelEntry, ModelQuant } from './catalog';
import { resolveVariant } from './catalog';

export interface CachedModelMeta {
  key: string;
  modelId: string;
  quant: ModelQuant;
  version: number;
  sizeBytes: number;
  sha256: string;
  storedAt: number;
  storage: 'opfs' | 'cache';
}

export interface DownloadProgress {
  key: string;
  modelId: string;
  quant: ModelQuant;
  loadedBytes: number;
  totalBytes: number;
  percent: number;
  stage: 'downloading' | 'verifying' | 'saving';
}

const OPFS_DIR = 'playmat-ai-models';
const CACHE_NAME = 'playmat-ai-models-v1';
const META_KEY = 'playmat.browserAi.cachedModels.v1';

export function modelCacheKey(modelId: string, quant: ModelQuant): string {
  return `${modelId}:${quant}`;
}

function fileNameFor(modelId: string, quant: ModelQuant): string {
  return `${modelId}.${quant}.pmweb`;
}

function readMetaMap(): Record<string, CachedModelMeta> {
  if (typeof localStorage === 'undefined') return {};
  try {
    const raw = localStorage.getItem(META_KEY);
    if (!raw) return {};
    return JSON.parse(raw) as Record<string, CachedModelMeta>;
  } catch {
    return {};
  }
}

function writeMetaMap(map: Record<string, CachedModelMeta>): void {
  if (typeof localStorage === 'undefined') return;
  try {
    localStorage.setItem(META_KEY, JSON.stringify(map));
  } catch {
    // Ignore quota errors
  }
}

async function getOpfsDir(): Promise<FileSystemDirectoryHandle | null> {
  try {
    if (typeof navigator === 'undefined' || !navigator.storage?.getDirectory) {
      return null;
    }
    const root = await navigator.storage.getDirectory();
    return await root.getDirectoryHandle(OPFS_DIR, { create: true });
  } catch {
    return null;
  }
}

export async function sha256Hex(bytes: Uint8Array): Promise<string> {
  if (typeof crypto === 'undefined' || !crypto.subtle) {
    return '';
  }
  const view = bytes.byteOffset === 0 && bytes.byteLength === bytes.buffer.byteLength
    ? (bytes.buffer as ArrayBuffer)
    : bytes.slice().buffer;
  const digest = await crypto.subtle.digest('SHA-256', view);
  return Array.from(new Uint8Array(digest))
    .map((b) => b.toString(16).padStart(2, '0'))
    .join('');
}

export async function listCachedModels(): Promise<Record<string, CachedModelMeta>> {
  const meta = readMetaMap();
  const opfs = await getOpfsDir();
  if (opfs) {
    const verified: Record<string, CachedModelMeta> = {};
    for (const [k, entry] of Object.entries(meta)) {
      if (entry.storage === 'opfs') {
        try {
          await opfs.getFileHandle(fileNameFor(entry.modelId, entry.quant));
          verified[k] = entry;
        } catch {
          // Prune stale metadata if OPFS file was evicted by browser
        }
      } else {
        verified[k] = entry;
      }
    }
    if (Object.keys(verified).length !== Object.keys(meta).length) {
      writeMetaMap(verified);
    }
    return verified;
  }
  return meta;
}

export async function getCachedModelBytes(modelId: string, quant: ModelQuant): Promise<Uint8Array | null> {
  const fname = fileNameFor(modelId, quant);
  const opfs = await getOpfsDir();
  if (opfs) {
    try {
      const fh = await opfs.getFileHandle(fname);
      const file = await fh.getFile();
      return new Uint8Array(await file.arrayBuffer());
    } catch {
      // Fall through to Cache API
    }
  }
  if (typeof caches !== 'undefined') {
    try {
      const cache = await caches.open(CACHE_NAME);
      const res = await cache.match(`/${OPFS_DIR}/${fname}`);
      if (res) {
        return new Uint8Array(await res.arrayBuffer());
      }
    } catch {
      // Ignore
    }
  }
  return null;
}

async function storeModelBytes(modelId: string, quant: ModelQuant, bytes: Uint8Array): Promise<'opfs' | 'cache'> {
  const fname = fileNameFor(modelId, quant);
  const opfs = await getOpfsDir();
  if (opfs) {
    try {
      const fh = await opfs.getFileHandle(fname, { create: true });
      const writable = await fh.createWritable();
      await writable.write(bytes as unknown as BufferSource);
      await writable.close();
      return 'opfs';
    } catch {
      // Fall back to Cache API if createWritable is unavailable (older Safari)
    }
  }
  if (typeof caches !== 'undefined') {
    const cache = await caches.open(CACHE_NAME);
    const copy = new Uint8Array(bytes.byteLength);
    copy.set(bytes);
    await cache.put(
      `/${OPFS_DIR}/${fname}`,
      new Response(copy.buffer, { headers: { 'Content-Type': 'application/octet-stream' } }),
    );
    return 'cache';
  }
  throw new Error('This browser does not support OPFS or Cache Storage for AI models.');
}

/**
 * Streams a `.pmweb` bundle directly from Hugging Face (`credentials: 'omit'`),
 * verifies SHA-256 if published in the manifest, and persists it into OPFS.
 */
export async function downloadModelBundle(
  model: BrowserModelEntry,
  quant: ModelQuant,
  onProgress?: (p: DownloadProgress) => void,
  signal?: AbortSignal,
): Promise<{ bytes: Uint8Array; meta: CachedModelMeta }> {
  const variant = resolveVariant(model, quant);
  if (!variant) {
    throw new Error(`No downloadable bundle for ${model.name} (${quant})`);
  }
  const key = modelCacheKey(model.id, variant.quant);
  const res = await fetch(variant.url, { credentials: 'omit', signal });
  if (!res.ok) {
    throw new Error(`Failed to download ${model.name} (HTTP ${res.status})`);
  }

  const headerTotal = Number(res.headers.get('content-length') || 0);
  const totalBytes = headerTotal > 0 ? headerTotal : variant.sizeBytes;
  let bytes: Uint8Array;

  if (res.body) {
    const reader = res.body.getReader();
    const chunks: Uint8Array[] = [];
    let loadedBytes = 0;
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      if (value) {
        chunks.push(value);
        loadedBytes += value.byteLength;
        onProgress?.({
          key,
          modelId: model.id,
          quant: variant.quant,
          loadedBytes,
          totalBytes: Math.max(totalBytes, loadedBytes),
          percent: totalBytes > 0 ? Math.min(99, Math.round((loadedBytes / totalBytes) * 100)) : 0,
          stage: 'downloading',
        });
      }
    }
    bytes = new Uint8Array(loadedBytes);
    let offset = 0;
    for (const chunk of chunks) {
      bytes.set(chunk, offset);
      offset += chunk.byteLength;
    }
  } else {
    bytes = new Uint8Array(await res.arrayBuffer());
  }

  // Validate PMWB magic header before saving
  if (bytes.byteLength < 12 || bytes[0] !== 0x50 || bytes[1] !== 0x4d || bytes[2] !== 0x57 || bytes[3] !== 0x42) {
    throw new Error(`Downloaded file for ${model.name} is not a valid .pmweb bundle.`);
  }

  onProgress?.({
    key,
    modelId: model.id,
    quant: variant.quant,
    loadedBytes: bytes.byteLength,
    totalBytes: bytes.byteLength,
    percent: 99,
    stage: 'verifying',
  });
  const actualSha = await sha256Hex(bytes);
  if (variant.sha256 && actualSha && actualSha !== variant.sha256.toLowerCase()) {
    throw new Error(`Integrity check failed for ${model.name}: SHA-256 mismatch.`);
  }

  onProgress?.({
    key,
    modelId: model.id,
    quant: variant.quant,
    loadedBytes: bytes.byteLength,
    totalBytes: bytes.byteLength,
    percent: 100,
    stage: 'saving',
  });
  const storage = await storeModelBytes(model.id, variant.quant, bytes);
  const meta: CachedModelMeta = {
    key,
    modelId: model.id,
    quant: variant.quant,
    version: model.version,
    sizeBytes: bytes.byteLength,
    sha256: actualSha,
    storedAt: Date.now(),
    storage,
  };
  const map = readMetaMap();
  map[key] = meta;
  writeMetaMap(map);
  return { bytes, meta };
}

export async function deleteCachedModel(modelId: string, quant: ModelQuant): Promise<void> {
  const fname = fileNameFor(modelId, quant);
  const opfs = await getOpfsDir();
  if (opfs) {
    try {
      await opfs.removeEntry(fname);
    } catch {
      // Ignore if absent
    }
  }
  if (typeof caches !== 'undefined') {
    try {
      const cache = await caches.open(CACHE_NAME);
      await cache.delete(`/${OPFS_DIR}/${fname}`);
    } catch {
      // Ignore
    }
  }
  const map = readMetaMap();
  delete map[modelCacheKey(modelId, quant)];
  writeMetaMap(map);
}

export async function clearAllCachedModels(): Promise<void> {
  const map = readMetaMap();
  for (const entry of Object.values(map)) {
    await deleteCachedModel(entry.modelId, entry.quant);
  }
  writeMetaMap({});
}

export function totalCachedBytes(cached: Record<string, CachedModelMeta>): number {
  return Object.values(cached).reduce((sum, item) => sum + (item.sizeBytes || 0), 0);
}
