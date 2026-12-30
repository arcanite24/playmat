import { useQuery, useQueryClient } from '@tanstack/react-query';
import { ImageDown, Play, Square } from 'lucide-react';
import { useEffect, useState, type FormEvent } from 'react';
import type { ImageWarmStatus } from '../../protocol/generated/views';
import { Button } from '../ui/Button';
import type { AdminApi } from './AdminScreen';
import { describeAge, formatBytes } from './adminFormat';
import styles from './AdminScreen.module.css';

const ALL_SIZES = ['normal', 'large', 'small', 'art_crop'] as const;

export function ImagesPage({ api }: { api: AdminApi }) {
  const client = useQueryClient();
  const statusQuery = useQuery({
    queryKey: ['admin', 'images', 'warm'],
    queryFn: () => api.adminImageWarmStatus(),
    refetchInterval: (query) => (query.state.data?.running ? 2_000 : 15_000),
  });
  const data = statusQuery.data;

  const [scope, setScope] = useState<'decks' | 'all'>('decks');
  const [sizes, setSizes] = useState<string[]>(['normal', 'large']);
  const [rate, setRate] = useState('4.5');
  const [nightly, setNightly] = useState(false);
  const [busy, setBusy] = useState(false);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState('');
  const [synced, setSynced] = useState(false);

  useEffect(() => {
    if (!data || synced) return;
    setScope(data.scope === 'all' ? 'all' : 'decks');
    if (data.sizes && data.sizes.length > 0) setSizes(data.sizes);
    if (typeof data.rate === 'number') setRate(String(data.rate));
    setNightly(Boolean(data.nightly));
    setSynced(true);
  }, [data, synced]);

  function toggleSize(size: string) {
    setSizes((prev) => (prev.includes(size) ? prev.filter((item) => item !== size) : [...prev, size]));
  }

  function updateStatus(next: ImageWarmStatus) {
    client.setQueryData(['admin', 'images', 'warm'], next);
  }

  async function start() {
    setBusy(true);
    setError('');
    setSaved(false);
    try {
      const parsedRate = Number(rate);
      const next = await api.adminImageWarmStart(
        scope,
        sizes.length > 0 ? sizes : ['normal', 'large'],
        Number.isFinite(parsedRate) ? parsedRate : undefined,
      );
      updateStatus(next);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }

  async function stop() {
    setBusy(true);
    setError('');
    try {
      const next = await api.adminImageWarmStop();
      updateStatus(next);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }

  async function saveSchedule(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError('');
    setSaved(false);
    try {
      const parsedRate = Number(rate);
      const next = await api.adminImageWarmSchedule(
        nightly,
        scope,
        sizes.length > 0 ? sizes : ['normal', 'large'],
        Number.isFinite(parsedRate) ? parsedRate : undefined,
      );
      updateStatus(next);
      setSaved(true);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }

  if (statusQuery.isPending) return <p className={styles.quiet}>Loading image cache status...</p>;
  if (statusQuery.isError) return <p className={styles.error} role="alert">{String(statusQuery.error)}</p>;
  if (!data) return null;

  const running = Boolean(data.running);
  const total = data.total ?? 0;
  const done = data.done ?? 0;
  const pct = total > 0 ? Math.min(100, Math.round((done / total) * 100)) : 0;
  const now = Date.now();

  return (
    <div className={styles.stack}>
      <section aria-labelledby="images-heading" className={styles.block}>
        <div className={styles.sectionHead}>
          <h2 id="images-heading">Image cache warmer</h2>
          {data.available && (
            running ? (
              <Button size="sm" variant="quiet" icon={<Square size={14} />} busy={busy} disabled={busy} onClick={() => void stop()}>
                Stop
              </Button>
            ) : (
              <Button size="sm" variant="decision" icon={<Play size={14} />} busy={busy} disabled={busy} onClick={() => void start()}>
                Start warming
              </Button>
            )
          )}
        </div>
        {!data.available ? (
          <p className={styles.quiet}>
            Server-side image warming is unavailable because <code>PLAYMAT_IMGCACHE_URL</code> is not set on this server.
          </p>
        ) : (
          <p className={styles.quiet}>
            Pre-populates the internal <code>imgcache</code> proxy in the background so players load card art from disk instead of waiting on Scryfall.
            Deck pool: {data.deckCards ?? 0} cards. Full catalog: {data.catalogCards ?? 0} cards.
          </p>
        )}

        <div className={styles.stats} role="status" aria-live="polite">
          <div>
            <strong>{running ? `${pct}%` : (data.phase ?? 'idle')}</strong>
            <span>{running ? `Warming (${done} / ${total})` : 'Status'}</span>
          </div>
          <div>
            <strong>{data.cached ?? 0}</strong>
            <span>Cache hits</span>
          </div>
          <div>
            <strong>{data.fetched ?? 0}</strong>
            <span>Fetched</span>
          </div>
          <div>
            <strong>{data.missing ?? 0}</strong>
            <span>Not found</span>
          </div>
          <div>
            <strong>{data.failed ?? 0}</strong>
            <span>Failed</span>
          </div>
          <div>
            <strong>{formatBytes(data.bytes ?? 0)}</strong>
            <span>Transferred</span>
          </div>
        </div>

        {data.lastRunAt ? (
          <p className={styles.quiet}>
            Last started {describeAge(data.lastRunAt, now)}
            {data.finishedAt ? `, finished ${describeAge(data.finishedAt, now)}.` : '.'}
          </p>
        ) : null}
        {data.lastError && <p className={styles.error} role="alert">{data.lastError}</p>}
      </section>

      <section aria-labelledby="images-settings" className={styles.block}>
        <h2 id="images-settings">Schedule and defaults</h2>
        <form onSubmit={(event) => void saveSchedule(event)}>
          <ul className={styles.settings}>
            <li className={styles.setting}>
              <label className={styles.settingText} htmlFor="warm-scope">
                <span className={styles.settingLabel}>Scope</span>
                <span className={styles.quiet}>Playable decks finishes quickly; Full catalog warms decks first, then every known card.</span>
              </label>
              <select
                id="warm-scope"
                className={styles.settingInput}
                value={scope}
                onChange={(e) => setScope(e.target.value === 'all' ? 'all' : 'decks')}
                disabled={busy}
              >
                <option value="decks">Playable decks</option>
                <option value="all">Full catalog</option>
              </select>
            </li>
            <li className={styles.setting}>
              <div className={styles.settingText}>
                <span className={styles.settingLabel}>Sizes</span>
                <span className={styles.quiet}>Normal also covers small board slots on the client.</span>
              </div>
              <div style={{ display: 'flex', gap: '0.75rem', flexWrap: 'wrap' }}>
                {ALL_SIZES.map((size) => (
                  <label key={size} style={{ display: 'inline-flex', alignItems: 'center', gap: '0.3rem' }}>
                    <input
                      type="checkbox"
                      checked={sizes.includes(size)}
                      onChange={() => toggleSize(size)}
                      disabled={busy}
                    />
                    <span>{size}</span>
                  </label>
                ))}
              </div>
            </li>
            <li className={styles.setting}>
              <label className={styles.settingText} htmlFor="warm-rate">
                <span className={styles.settingLabel}>Upstream rate (req/s)</span>
                <span className={styles.quiet}>Clamped between 0.5 and 8.0 so Scryfall stays comfortable. Cache hits do not wait.</span>
              </label>
              <input
                id="warm-rate"
                className={styles.settingInput}
                type="number"
                step="0.5"
                min="0.5"
                max="8"
                value={rate}
                onChange={(e) => setRate(e.target.value)}
                disabled={busy}
              />
            </li>
            <li className={styles.setting}>
              <label className={styles.settingText} htmlFor="warm-nightly">
                <span className={styles.settingLabel}>Nightly sync</span>
                <span className={styles.quiet}>Automatically checks once every 24 hours and caches any newly added or missing cards.</span>
              </label>
              <input
                id="warm-nightly"
                type="checkbox"
                checked={nightly}
                onChange={(e) => setNightly(e.target.checked)}
                disabled={busy}
              />
            </li>
          </ul>
          <div style={{ display: 'flex', gap: '0.75rem', alignItems: 'center', marginTop: '0.75rem' }}>
            <Button type="submit" size="sm" variant="print" icon={<ImageDown size={14} />} busy={busy} disabled={busy || sizes.length === 0}>
              Save schedule
            </Button>
            {saved && <span className={styles.quiet} role="status">Saved.</span>}
            {error && <span className={styles.error} role="alert">{error}</span>}
          </div>
        </form>
      </section>
    </div>
  );
}
