import { useEffect } from 'react';
import { Check, Cpu, Download, Sparkles, Trash2, X } from 'lucide-react';
import { useBrowserAi } from '../../core/ai/browserAiManager';
import {
  findModel,
  formatBytes,
  resolveVariant,
  type ModelQuant,
} from '../../core/ai/catalog';
import { modelCacheKey } from '../../core/ai/modelStore';
import styles from './BrowserAiPicker.module.css';

const DEPTH_CHOICES = [
  { iters: 64, label: 'Fast (64)' },
  { iters: 128, label: 'Balanced (128)' },
  { iters: 256, label: 'Deep (256)' },
  { iters: 512, label: 'Max (512)' },
] as const;

export interface BrowserAiPickerProps {
  modelId: string;
  quant: ModelQuant;
  iters: number;
  compact?: boolean;
  onChange(patch: { modelId?: string; quant?: ModelQuant; iters?: number }): void;
}

export function BrowserAiPicker({ modelId, quant, iters, compact = false, onChange }: BrowserAiPickerProps) {
  const {
    initialized,
    hardware,
    catalog,
    cached,
    downloads,
    downloadErrors,
    initialize,
    downloadModel,
    cancelDownload,
    deleteModel,
  } = useBrowserAi();

  useEffect(() => {
    if (!initialized) void initialize();
  }, [initialized, initialize]);

  const selectedModel = findModel(catalog, modelId) ?? catalog[0];
  const hasQ4 = Boolean(selectedModel?.variants.q4_0);

  return (
    <div className={styles.root}>
      {hardware && (
        <div className={styles.hardwareBar}>
          <span className={styles.hardwareTag}>
            <Cpu size={14} />
            {hardware.webgpu
              ? `WebGPU (${hardware.webgpuAdapter ?? 'GPU'})`
              : hardware.wasmSimd
                ? `CPU WASM SIMD (${hardware.cores} threads)`
                : `CPU WASM (${hardware.cores} threads)`}
          </span>
          <span>Models download once from Hugging Face and stay cached offline.</span>
        </div>
      )}

      <div className={styles.list} role="radiogroup" aria-label="Browser neural AI models">
        {catalog.map((model) => {
          const effectiveQuant: ModelQuant = model.variants[quant] ? quant : model.defaultQuant;
          const variant = resolveVariant(model, effectiveQuant);
          const key = modelCacheKey(model.id, effectiveQuant);
          const meta = cached[key];
          const progress = downloads[key];
          const err = downloadErrors[key];
          const selected = model.id === modelId;
          const recommended = hardware?.recommendedModelId === model.id;
          const hasUpdate = Boolean(
            meta && variant && ((variant.sha256 && meta.sha256 && variant.sha256 !== meta.sha256) || model.version > meta.version),
          );

          return (
            <div
              key={model.id}
              role="radio"
              tabIndex={0}
              aria-checked={selected}
              className={selected ? styles.cardSelected : styles.card}
              onClick={() => {
                const nextQuant: ModelQuant = model.variants[quant] ? quant : model.defaultQuant;
                onChange({ modelId: model.id, quant: nextQuant });
              }}
              onKeyDown={(e) => {
                if (e.key === 'Enter' || e.key === ' ') {
                  e.preventDefault();
                  const nextQuant: ModelQuant = model.variants[quant] ? quant : model.defaultQuant;
                  onChange({ modelId: model.id, quant: nextQuant });
                }
              }}
            >
              <div className={styles.cardTop}>
                <div className={styles.titleGroup}>
                  <span className={styles.modelName}>{model.name}</span>
                  <span className={styles.version}>v{model.version}</span>
                  <span className={styles.badge}>{model.tier} · {model.paramsM.toFixed(1)}M</span>
                  {recommended && (
                    <span className={styles.badgeRec}>
                      <Sparkles size={10} /> Recommended
                    </span>
                  )}
                  {meta && !hasUpdate && (
                    <span className={styles.badgeReady}>
                      <Check size={10} /> Ready offline
                    </span>
                  )}
                  {hasUpdate && <span className={styles.badgeRec}>Update available</span>}
                </div>

                <div className={styles.actions} onClick={(e) => e.stopPropagation()}>
                  {progress ? (
                    <button
                      type="button"
                      className={styles.miniBtn}
                      onClick={() => cancelDownload(model.id, effectiveQuant)}
                    >
                      <X size={12} /> Cancel ({progress.percent}%)
                    </button>
                  ) : meta && !hasUpdate ? (
                    <button
                      type="button"
                      className={styles.miniBtn}
                      title="Delete cached model"
                      onClick={() => void deleteModel(model.id, effectiveQuant)}
                    >
                      <Trash2 size={12} /> Remove
                    </button>
                  ) : (
                    <button
                      type="button"
                      className={styles.miniBtn}
                      onClick={() => void downloadModel(model.id, effectiveQuant)}
                    >
                      <Download size={12} /> {hasUpdate ? 'Update' : 'Download'}
                    </button>
                  )}
                </div>
              </div>

              {!compact && <div className={styles.tagline}>{model.tagline}</div>}

              <div className={styles.metaRow}>
                <span>
                  {variant ? `${formatBytes(variant.sizeBytes)} (${effectiveQuant.toUpperCase()})` : ''}
                  {model.buckets === 32768 ? ' · 32k cards' : ' · 4k cards'}
                </span>
                <span>{model.recommendedFor}</span>
              </div>

              {progress && (
                <div className={styles.progressTrack} aria-label={`Downloading ${model.name}`}>
                  <div className={styles.progressFill} style={{ width: `${progress.percent}%` }} />
                </div>
              )}
              {err && <div className={styles.errorText}>{err}</div>}
            </div>
          );
        })}
      </div>

      <div className={styles.controlsRow}>
        <div className={styles.depthGroup}>
          <span className={styles.subLabel}>Thinking Depth (MCTS Simulations)</span>
          <div className={styles.depthPills} role="radiogroup" aria-label="Browser AI thinking depth">
            {DEPTH_CHOICES.map((c) => (
              <button
                key={c.iters}
                type="button"
                role="radio"
                aria-checked={iters === c.iters}
                className={iters === c.iters ? styles.pillOn : styles.pill}
                onClick={() => onChange({ iters: c.iters })}
              >
                {c.label}
              </button>
            ))}
          </div>
        </div>

        {hasQ4 && (
          <label className={styles.check}>
            <input
              type="checkbox"
              checked={quant === 'q4_0'}
              onChange={(e) => onChange({ quant: e.target.checked ? 'q4_0' : 'q8_0' })}
            />
            Compact 4-bit weights (smaller download, lower RAM)
          </label>
        )}
      </div>
    </div>
  );
}
