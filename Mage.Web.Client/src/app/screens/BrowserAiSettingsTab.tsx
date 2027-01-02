import { useEffect } from 'react';
import { Gauge, RefreshCw, Trash2 } from 'lucide-react';
import { useBrowserAi } from '../../core/ai/browserAiManager';
import {
  findModel,
  formatBytes,
  type BackendPreference,
} from '../../core/ai/catalog';
import { totalCachedBytes } from '../../core/ai/modelStore';
import { Button } from '../ui/Button';
import styles from './BrowserAiPicker.module.css';

const BACKEND_CHOICES: { value: BackendPreference; label: string }[] = [
  { value: 'auto', label: 'Auto (Recommended)' },
  { value: 'webgpu', label: 'WebGPU GPU' },
  { value: 'cpu', label: 'CPU WASM SIMD' },
];

export function BrowserAiSettingsTab() {
  const {
    initialized,
    hardware,
    backendPref,
    activeBackend,
    catalog,
    cached,
    benchmark,
    benchmarking,
    benchmarkError,
    initialize,
    refreshCatalog,
    setBackendPref,
    deleteModel,
    clearCache,
    runBenchmark,
  } = useBrowserAi();

  useEffect(() => {
    if (!initialized) void initialize();
  }, [initialized, initialize]);

  const cachedList = Object.values(cached);
  const usedBytes = totalCachedBytes(cached);

  return (
    <div className={styles.settingsGrid}>
      <div className={styles.statsBox}>
        <div className={styles.statItem}>
          <span className={styles.statLabel}>Compute Backend</span>
          <span className={styles.statValue}>
            {hardware?.webgpu ? `WebGPU (${hardware.webgpuAdapter ?? 'GPU'})` : 'CPU only'}
          </span>
        </div>
        <div className={styles.statItem}>
          <span className={styles.statLabel}>WASM Acceleration</span>
          <span className={styles.statValue}>
            {hardware?.wasmSimd ? 'SIMD128' : 'Scalar'}
            {hardware?.sharedArrayBuffer ? ' · Multi-thread' : ' · Single-thread'}
          </span>
        </div>
        <div className={styles.statItem}>
          <span className={styles.statLabel}>Device Hardware</span>
          <span className={styles.statValue}>
            {hardware?.cores ?? '?'} cores{hardware?.memoryGb ? ` · ${hardware.memoryGb} GB RAM` : ''}
          </span>
        </div>
        <div className={styles.statItem}>
          <span className={styles.statLabel}>Cached Storage</span>
          <span className={styles.statValue}>
            {cachedList.length} {cachedList.length === 1 ? 'model' : 'models'} ({formatBytes(usedBytes)})
          </span>
        </div>
      </div>

      <div className={styles.depthGroup}>
        <span className={styles.subLabel}>Preferred Inference Backend</span>
        <div className={styles.depthPills} role="radiogroup" aria-label="Preferred inference backend">
          {BACKEND_CHOICES.map((opt) => (
            <button
              key={opt.value}
              type="button"
              role="radio"
              aria-checked={backendPref === opt.value}
              className={backendPref === opt.value ? styles.pillOn : styles.pill}
              onClick={() => void setBackendPref(opt.value)}
            >
              {opt.label}
            </button>
          ))}
        </div>
      </div>

      <div className={styles.controlsRow}>
        <div className={styles.statItem}>
          <span className={styles.statLabel}>Device Speed Test</span>
          <span className={styles.statValue}>
            {benchmark
              ? `${benchmark.evalsPerSec.toFixed(1)} evals/s (${benchmark.msPerEval.toFixed(1)} ms/eval, ${benchmark.backend})${benchmark.webgpuGflops ? ` · WebGPU ${benchmark.webgpuGflops.toFixed(1)} GFLOPS` : ''}`
              : `Active runtime: ${activeBackend}`}
          </span>
          {benchmarkError && (
            <span className={styles.tagline} role="alert">{benchmarkError}</span>
          )}
        </div>
        <Button
          variant="print"
          busy={benchmarking}
          onClick={() => void runBenchmark(cachedList[0]?.modelId ?? 'builtin', cachedList[0]?.quant).catch(() => undefined)}
        >
          <Gauge size={14} /> Run Benchmark
        </Button>
      </div>

      <div className={styles.root}>
        <div className={styles.cardTop}>
          <span className={styles.subLabel}>Downloaded Models (OPFS Cache)</span>
          <div className={styles.actions}>
            <button type="button" className={styles.miniBtn} onClick={() => void refreshCatalog()}>
              <RefreshCw size={12} /> Check Updates
            </button>
            {cachedList.length > 0 && (
              <button type="button" className={styles.miniBtn} onClick={() => void clearCache()}>
                <Trash2 size={12} /> Clear All
              </button>
            )}
          </div>
        </div>

        {cachedList.length === 0 ? (
          <p className={styles.tagline}>
            No browser neural models downloaded yet. Pick a model in AI Settings or Solo Play to download it once from Hugging Face.
          </p>
        ) : (
          <div className={styles.list}>
            {cachedList.map((entry) => {
              const model = findModel(catalog, entry.modelId);
              return (
                <div key={entry.key} className={styles.cacheRow}>
                  <div className={styles.statItem}>
                    <span className={styles.statValue}>
                      {model?.name ?? entry.modelId} v{entry.version} ({entry.quant.toUpperCase()})
                    </span>
                    <span className={styles.statLabel}>
                      {formatBytes(entry.sizeBytes)} · {entry.storage.toUpperCase()}
                    </span>
                  </div>
                  <button
                    type="button"
                    className={styles.miniBtn}
                    onClick={() => void deleteModel(entry.modelId, entry.quant)}
                  >
                    <Trash2 size={12} /> Delete
                  </button>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}
