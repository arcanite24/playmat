/**
 * Versioned catalog of non-WotC MTG-inspired Mana@Home neural models for in-browser AI,
 * hosted directly on Hugging Face (`nerijs/playmat-ai-checkpoints`) with offline fallback.
 */

export type ModelQuant = 'q8_0' | 'q4_0' | 'f32';
export type ModelArch = 'tx' | 'txv2' | 'txv3';
export type BackendPreference = 'auto' | 'webgpu' | 'cpu';

export interface ModelVariant {
  quant: ModelQuant;
  file: string;
  url: string;
  sizeBytes: number;
  sha256: string;
}

export interface BrowserModelEntry {
  id: string;
  name: string;
  version: number;
  tier: string;
  arch: ModelArch;
  paramsM: number;
  buckets: 4096 | 32768;
  obsVersion: number;
  sourceCheckpoint: string;
  tagline: string;
  recommendedFor: string;
  defaultQuant: ModelQuant;
  defaultIters: number;
  variants: Partial<Record<ModelQuant, ModelVariant>>;
}

export interface BrowserManifest {
  schema: string;
  repo: string;
  updatedAt: string;
  models: BrowserModelEntry[];
}

export interface HardwareProfile {
  webgpu: boolean;
  webgpuAdapter: string | null;
  shaderF16: boolean;
  wasmSimd: boolean;
  sharedArrayBuffer: boolean;
  cores: number;
  memoryGb: number | null;
  recommendedModelId: string;
  recommendedQuant: ModelQuant;
  recommendedBackend: 'webgpu' | 'wasm-simd' | 'wasm';
}

export const HF_REPO = 'nerijs/playmat-ai-checkpoints';
export const HF_BASE_URL = `https://huggingface.co/${HF_REPO}/resolve/main/browser`;
export const HF_MANIFEST_URL = `${HF_BASE_URL}/manifest.json`;

const MANIFEST_CACHE_KEY = 'playmat.browserAi.manifest.v1';
const MANIFEST_TTL_MS = 6 * 60 * 60 * 1000;

/**
 * Built-in fallback roster (works offline before any manifest fetch).
 * Names are original MTG-inspired fantasy titles verified against card_registry_32k.txt.
 */
export const DEFAULT_BROWSER_MODELS: BrowserModelEntry[] = [
  {
    id: 'sparkthopter-v1',
    name: 'Sparkthopter',
    version: 1,
    tier: 'Tiny',
    arch: 'tx',
    paramsM: 2.06,
    buckets: 4096,
    obsVersion: 4,
    sourceCheckpoint: 'phase5-final-1.3m-v4-soup',
    tagline: 'Instant, lightweight neural opponent for phones and older laptops.',
    recommendedFor: 'Phones, tablets, low-power CPUs',
    defaultQuant: 'q8_0',
    defaultIters: 64,
    variants: {
      q8_0: {
        quant: 'q8_0',
        file: 'sparkthopter-v1.q8_0.pmweb',
        url: `${HF_BASE_URL}/sparkthopter-v1.q8_0.pmweb`,
        sizeBytes: 2_865_860,
        sha256: '54ed8a96437d38980de9987babbe40df65dae8d720663279da9247e27810e9ac',
      },
    },
  },
  {
    id: 'spellweaver-v1',
    name: 'Spellweaver',
    version: 1,
    tier: 'Small',
    arch: 'tx',
    paramsM: 5.08,
    buckets: 4096,
    obsVersion: 4,
    sourceCheckpoint: 'p6pre-5m-carddrop',
    tagline: 'Balanced tempo and threat awareness with snappy CPU turns.',
    recommendedFor: 'All laptops and mobile devices',
    defaultQuant: 'q8_0',
    defaultIters: 96,
    variants: {
      q8_0: {
        quant: 'q8_0',
        file: 'spellweaver-v1.q8_0.pmweb',
        url: `${HF_BASE_URL}/spellweaver-v1.q8_0.pmweb`,
        sizeBytes: 7_114_004,
        sha256: '3fb7d65adc351fcb68b5e6baa483c5ecc1936103d93a53c80a33d75c8bee1e7f',
      },
    },
  },
  {
    id: 'riftmage-v1',
    name: 'Riftmage',
    version: 1,
    tier: 'Medium',
    arch: 'tx',
    paramsM: 10.1,
    buckets: 4096,
    obsVersion: 4,
    sourceCheckpoint: 'phase6-final-10m-v4-soup',
    tagline: 'Sharp tactical combat and stack sequencing at desktop speed.',
    recommendedFor: 'Modern laptops and desktops',
    defaultQuant: 'q8_0',
    defaultIters: 128,
    variants: {
      q8_0: {
        quant: 'q8_0',
        file: 'riftmage-v1.q8_0.pmweb',
        url: `${HF_BASE_URL}/riftmage-v1.q8_0.pmweb`,
        sizeBytes: 12_255_188,
        sha256: '2953a12a60c3204d0d428f1297ece047b1ef2b35668f6c93c036a66a9f34b722',
      },
      q4_0: {
        quant: 'q4_0',
        file: 'riftmage-v1.q4_0.pmweb',
        url: `${HF_BASE_URL}/riftmage-v1.q4_0.pmweb`,
        sizeBytes: 7_477_156,
        sha256: '4c9c509accaa22586e0b82509a2ab6fef66279e34fe87fd183540ba47e24df4e',
      },
    },
  },
  {
    id: 'grand-artificer-v1',
    name: 'Grand Artificer',
    version: 1,
    tier: 'Large',
    arch: 'txv2',
    paramsM: 33.81,
    buckets: 32768,
    obsVersion: 5,
    sourceCheckpoint: 'phase7-final-28m-v5-soup',
    tagline: '32k-card TxV2 model with the strongest generalization across decks.',
    recommendedFor: 'Desktops and WebGPU-capable laptops',
    defaultQuant: 'q8_0',
    defaultIters: 128,
    variants: {
      q8_0: {
        quant: 'q8_0',
        file: 'grand-artificer-v1.q8_0.pmweb',
        url: `${HF_BASE_URL}/grand-artificer-v1.q8_0.pmweb`,
        sizeBytes: 40_962_324,
        sha256: '3fc5e2201428db6b2baf628c1e81db1839ff87fc81d91142a94165b36ffe1159',
      },
      q4_0: {
        quant: 'q4_0',
        file: 'grand-artificer-v1.q4_0.pmweb',
        url: `${HF_BASE_URL}/grand-artificer-v1.q4_0.pmweb`,
        sizeBytes: 25_549_012,
        sha256: '96f27eb4f7ec81ece65a87b60b68e1016b3657f9f2bc9154ff98bdc6675cb286',
      },
    },
  },
  {
    id: 'astral-wyrm-v1',
    name: 'Astral Wyrm',
    version: 1,
    tier: 'Flagship',
    arch: 'txv2',
    paramsM: 55.55,
    buckets: 32768,
    obsVersion: 5,
    sourceCheckpoint: 'phase7-final-51m-v5-soup',
    tagline: 'Flagship 10-layer TxV2 powerhouse built for WebGPU GPUs.',
    recommendedFor: 'Desktop GPUs and Apple Silicon (WebGPU)',
    defaultQuant: 'q8_0',
    defaultIters: 192,
    variants: {
      q8_0: {
        quant: 'q8_0',
        file: 'astral-wyrm-v1.q8_0.pmweb',
        url: `${HF_BASE_URL}/astral-wyrm-v1.q8_0.pmweb`,
        sizeBytes: 67_843_204,
        sha256: '3c882caebd5ac6e6b4229bc2b3d180efa8579e0e1709e8d8456e66ebca796cc3',
      },
      q4_0: {
        quant: 'q4_0',
        file: 'astral-wyrm-v1.q4_0.pmweb',
        url: `${HF_BASE_URL}/astral-wyrm-v1.q4_0.pmweb`,
        sizeBytes: 42_413_140,
        sha256: 'b7acac9dcf3df57ebffa01c904674a0ee70643cd5ac290095e49761007f7b85c',
      },
    },
  },
];

export function findModel(catalog: readonly BrowserModelEntry[], id: string): BrowserModelEntry | undefined {
  return catalog.find((m) => m.id === id);
}

export function resolveVariant(model: BrowserModelEntry, quant: ModelQuant): ModelVariant | undefined {
  return model.variants[quant] ?? model.variants[model.defaultQuant] ?? Object.values(model.variants)[0];
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B';
  if (bytes < 1024) return `${Math.round(bytes)} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

/**
 * Fetches the live Hugging Face manifest (with 6-hour localStorage cache) and merges it over defaults.
 */
export async function fetchBrowserCatalog(forceRefresh = false): Promise<BrowserModelEntry[]> {
  if (!forceRefresh && typeof localStorage !== 'undefined') {
    try {
      const raw = localStorage.getItem(MANIFEST_CACHE_KEY);
      if (raw) {
        const parsed = JSON.parse(raw) as { fetchedAt: number; manifest: BrowserManifest };
        if (Date.now() - parsed.fetchedAt < MANIFEST_TTL_MS && Array.isArray(parsed.manifest?.models)) {
          return mergeManifestModels(parsed.manifest.models);
        }
      }
    } catch {
      // Ignore corrupt cache
    }
  }
  try {
    const res = await fetch(HF_MANIFEST_URL, { credentials: 'omit', cache: 'no-cache' });
    if (!res.ok) return DEFAULT_BROWSER_MODELS;
    const manifest = (await res.json()) as BrowserManifest;
    if (!Array.isArray(manifest.models) || manifest.models.length === 0) {
      return DEFAULT_BROWSER_MODELS;
    }
    if (typeof localStorage !== 'undefined') {
      try {
        localStorage.setItem(MANIFEST_CACHE_KEY, JSON.stringify({ fetchedAt: Date.now(), manifest }));
      } catch {
        // Ignore storage quota errors
      }
    }
    return mergeManifestModels(manifest.models);
  } catch {
    return DEFAULT_BROWSER_MODELS;
  }
}

function mergeManifestModels(remote: BrowserModelEntry[]): BrowserModelEntry[] {
  const byId = new Map<string, BrowserModelEntry>();
  for (const m of DEFAULT_BROWSER_MODELS) {
    byId.set(m.id, m);
  }
  for (const r of remote) {
    if (!r?.id || !r.variants) continue;
    const base = byId.get(r.id);
    byId.set(r.id, base ? { ...base, ...r, variants: { ...base.variants, ...r.variants } } : r);
  }
  return Array.from(byId.values());
}

/** Minimal valid WASM module containing a v128.const SIMD128 instruction. */
const WASM_SIMD_PROBE = new Uint8Array([
  0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00,
  0x01, 0x05, 0x01, 0x60, 0x00, 0x01, 0x7b,
  0x03, 0x02, 0x01, 0x00,
  0x0a, 0x16, 0x01, 0x14, 0x00, 0xfd, 0x0c,
  0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x0b,
]);

export function supportsWasmSimd(): boolean {
  try {
    return typeof WebAssembly !== 'undefined' && WebAssembly.validate(WASM_SIMD_PROBE);
  } catch {
    return false;
  }
}

interface NavigatorGpuLike {
  requestAdapter(opts?: { powerPreference?: string }): Promise<{
    features?: { has(name: string): boolean };
    info?: { description?: string; vendor?: string; architecture?: string };
  } | null>;
}

/**
 * Probes browser compute capabilities (WebGPU, shader-f16, WASM SIMD128, SAB, cores, RAM)
 * and selects the recommended Mana@Home model tier and quantization.
 */
export async function detectHardware(): Promise<HardwareProfile> {
  const wasmSimd = supportsWasmSimd();
  const sharedArrayBuffer = typeof SharedArrayBuffer !== 'undefined' && Boolean(globalThis.crossOriginIsolated);
  const cores = typeof navigator !== 'undefined' && navigator.hardwareConcurrency ? navigator.hardwareConcurrency : 4;
  const memoryGb =
    typeof navigator !== 'undefined' && typeof (navigator as { deviceMemory?: number }).deviceMemory === 'number'
      ? (navigator as { deviceMemory?: number }).deviceMemory!
      : null;

  let webgpu = false;
  let webgpuAdapter: string | null = null;
  let shaderF16 = false;
  const gpu = typeof navigator !== 'undefined' ? (navigator as { gpu?: NavigatorGpuLike }).gpu : undefined;
  if (gpu) {
    try {
      const adapter = await gpu.requestAdapter({ powerPreference: 'high-performance' });
      if (adapter) {
        webgpu = true;
        shaderF16 = Boolean(adapter.features?.has('shader-f16'));
        const info = adapter.info;
        const label = [info?.vendor, info?.architecture, info?.description].filter(Boolean).join(' ').trim();
        webgpuAdapter = label || 'WebGPU GPU';
      }
    } catch {
      webgpu = false;
    }
  }

  let recommendedModelId = 'spellweaver-v1';
  let recommendedQuant: ModelQuant = 'q8_0';
  if (webgpu && (memoryGb === null || memoryGb >= 8)) {
    recommendedModelId = cores >= 8 ? 'astral-wyrm-v1' : 'grand-artificer-v1';
    recommendedQuant = 'q8_0';
  } else if (webgpu) {
    recommendedModelId = 'grand-artificer-v1';
    recommendedQuant = 'q4_0';
  } else if (wasmSimd && cores >= 6 && (memoryGb === null || memoryGb >= 6)) {
    recommendedModelId = 'riftmage-v1';
    recommendedQuant = 'q8_0';
  } else if (wasmSimd && cores >= 4) {
    recommendedModelId = 'spellweaver-v1';
    recommendedQuant = 'q8_0';
  } else {
    recommendedModelId = 'sparkthopter-v1';
    recommendedQuant = 'q8_0';
  }

  const recommendedBackend: HardwareProfile['recommendedBackend'] = webgpu
    ? 'webgpu'
    : wasmSimd
      ? 'wasm-simd'
      : 'wasm';

  return {
    webgpu,
    webgpuAdapter,
    shaderF16,
    wasmSimd,
    sharedArrayBuffer,
    cores,
    memoryGb,
    recommendedModelId,
    recommendedQuant,
    recommendedBackend,
  };
}
