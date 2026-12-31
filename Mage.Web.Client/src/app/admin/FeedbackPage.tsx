import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Check, Eye, RotateCcw } from 'lucide-react';
import { useMemo, useState } from 'react';
import type { createApi } from '../../protocol/generated/api';
import type { FeedbackEntry } from '../../protocol/generated/views';
import { Button } from '../ui/Button';
import { Field } from '../ui/Field';
import { describeAge, formatDate } from './adminFormat';
import styles from './AdminScreen.module.css';

type AdminApi = ReturnType<typeof createApi>;

const STATUS_FILTERS = [
  { value: 'new', label: 'New' },
  { value: 'seen', label: 'Seen' },
  { value: 'done', label: 'Done' },
  { value: 'all', label: 'All' },
] as const;

const TYPE_FILTERS = [
  { value: 'all', label: 'All types' },
  { value: 'bug', label: 'Bug' },
  { value: 'idea', label: 'Idea' },
  { value: 'other', label: 'Other' },
] as const;

function parseContext(context?: string | null): { route?: string; version?: string } {
  if (!context) return {};
  const parts = context.split('·').map((p) => p.trim()).filter(Boolean);
  if (parts.length === 0) return {};
  if (parts.length === 1) return { route: parts[0] };
  return { route: parts[0], version: parts.slice(1).join(' · ') };
}

function typeChipClass(type?: string | null): string {
  if (type === 'bug') return styles.chipBug;
  if (type === 'idea') return styles.chipIdea;
  return styles.chipOther;
}

function statusChipClass(status?: string | null): string {
  if (status === 'new') return styles.chipNew;
  if (status === 'done') return styles.chipDone;
  return styles.chip;
}

/** What players sent with Send feedback, to triage, note, and resolve. */
export function FeedbackPage({ api }: { api: AdminApi }) {
  const [status, setStatus] = useState<string>('new');
  const [typeFilter, setTypeFilter] = useState<string>('all');
  const [search, setSearch] = useState('');

  const feedback = useQuery({
    queryKey: ['admin', 'feedback', 'all'],
    queryFn: () => api.adminFeedback(null),
    refetchInterval: 30_000,
  });

  const now = feedback.dataUpdatedAt;
  const entries = useMemo(() => feedback.data ?? [], [feedback.data]);

  const statusCounts = useMemo(() => {
    const counts: Record<string, number> = { new: 0, seen: 0, done: 0, all: entries.length };
    for (const entry of entries) {
      const s = entry.status ?? 'new';
      counts[s] = (counts[s] ?? 0) + 1;
    }
    return counts;
  }, [entries]);

  const typeCounts = useMemo(() => {
    const counts: Record<string, number> = { all: 0, bug: 0, idea: 0, other: 0 };
    for (const entry of entries) {
      if (status !== 'all' && entry.status !== status) continue;
      counts.all += 1;
      const t = entry.type ?? 'other';
      counts[t] = (counts[t] ?? 0) + 1;
    }
    return counts;
  }, [entries, status]);

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    return entries.filter((entry) => {
      if (status !== 'all' && entry.status !== status) return false;
      if (typeFilter !== 'all' && entry.type !== typeFilter) return false;
      if (!q) return true;
      return [entry.title, entry.message, entry.userName, entry.context, entry.note, entry.handledBy]
        .filter(Boolean)
        .some((field) => String(field).toLowerCase().includes(q));
    });
  }, [entries, status, typeFilter, search]);

  return (
    <div className={styles.block}>
      <div className={styles.toolbarBar}>
        <div className={styles.stack}>
          <div className={styles.filterGroup} role="group" aria-label="Filter by status">
            {STATUS_FILTERS.map((filter) => (
              <button
                key={filter.value}
                type="button"
                className={styles.filterPill}
                aria-pressed={status === filter.value}
                onClick={() => setStatus(filter.value)}
              >
                <span>{filter.label}</span>
                <span className={styles.pillCount}>{statusCounts[filter.value] ?? 0}</span>
              </button>
            ))}
          </div>
          <div className={styles.filterGroup} role="group" aria-label="Filter by type">
            {TYPE_FILTERS.map((filter) => (
              <button
                key={filter.value}
                type="button"
                className={styles.filterPill}
                aria-pressed={typeFilter === filter.value}
                onClick={() => setTypeFilter(filter.value)}
              >
                <span>{filter.label}</span>
                <span className={styles.pillCount}>{typeCounts[filter.value] ?? 0}</span>
              </button>
            ))}
          </div>
        </div>
        <div className={styles.searchField}>
          <Field
            label="Search reports"
            value={search}
            placeholder="Card, player, route, note"
            onChange={(event) => setSearch(event.target.value)}
          />
        </div>
      </div>

      {feedback.error && <p className={styles.error}>{String(feedback.error)}</p>}
      {feedback.isLoading && <p className={styles.quiet}>Loading feedback…</p>}

      {!feedback.isLoading && filtered.length === 0 && (
        <div className={styles.emptyState}>
          <strong>{status === 'new' && !search && typeFilter === 'all' ? 'Inbox is clear' : 'No matching reports'}</strong>
          <p>
            {status === 'new' && !search && typeFilter === 'all'
              ? 'Players send bug reports and ideas from Send feedback in the account menu.'
              : 'Try switching status, type filter, or clearing your search.'}
          </p>
        </div>
      )}

      {filtered.length > 0 && (
        <ul className={styles.reports}>
          {filtered.map((entry) => <Item key={entry.id} api={api} entry={entry} now={now} />)}
        </ul>
      )}
    </div>
  );
}

function Item({ api, entry, now }: { api: AdminApi; entry: FeedbackEntry; now: number }) {
  const client = useQueryClient();
  const [note, setNote] = useState(entry.note ?? '');
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const { route, version } = parseContext(entry.context);
  const cleanTitle = (entry.title ?? '').trim();
  const cleanMessage = (entry.message ?? '').trim();
  const showSeparateTitle = Boolean(cleanTitle) && cleanMessage !== cleanTitle && !cleanTitle.endsWith('…');

  async function mark(nextStatus: string) {
    setBusy(nextStatus);
    setError(null);
    try {
      await api.adminFeedbackMark(entry.id!, nextStatus, note.trim() || null);
      await Promise.all([
        client.invalidateQueries({ queryKey: ['admin', 'feedback'] }),
        client.invalidateQueries({ queryKey: ['admin', 'navFeedback'] }),
      ]);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
    } finally {
      setBusy(null);
    }
  }

  return (
    <li className={styles.report}>
      <div className={styles.reportMeta}>
        <span className={[styles.chip, typeChipClass(entry.type)].join(' ')}>{entry.type || 'other'}</span>
        <span className={[styles.chip, statusChipClass(entry.status)].join(' ')}>{entry.status || 'new'}</span>
        <strong>{entry.userName}</strong>
        <span title={formatDate(entry.createdAt ?? 0)}>{describeAge(entry.createdAt ?? 0, now)}</span>
        {route && <span className={styles.contextChip}>{route}</span>}
        {version && <span className={styles.contextChip}>{version}</span>}
        <span className={styles.quiet}>#{entry.id}</span>
      </div>

      {showSeparateTitle && <p className={styles.reportTitle}>{cleanTitle}</p>}
      <p className={styles.reportBody}>{cleanMessage || cleanTitle}</p>

      {entry.handledBy && (
        <p className={styles.quiet}>
          {entry.status} by {entry.handledBy}{entry.note ? `: ${entry.note}` : ''}
        </p>
      )}

      <div className={styles.reportFoot}>
        <div className={styles.reportNoteField}>
          <Field
            label="Note"
            value={note}
            maxLength={300}
            placeholder="e.g. fixed in commit or linked issue"
            onChange={(event) => setNote(event.target.value)}
          />
        </div>
        <div className={styles.inline}>
          {entry.status === 'new' && (
            <Button size="sm" variant="quiet" icon={<Eye size={14} />} busy={busy === 'seen'} disabled={busy !== null} onClick={() => mark('seen')}>
              Mark seen
            </Button>
          )}
          {entry.status !== 'done' && (
            <Button size="sm" icon={<Check size={14} />} busy={busy === 'done'} disabled={busy !== null} onClick={() => mark('done')}>
              Mark done
            </Button>
          )}
          {entry.status !== 'new' && (
            <Button size="sm" variant="quiet" icon={<RotateCcw size={14} />} busy={busy === 'new'} disabled={busy !== null} onClick={() => mark('new')}>
              Reopen
            </Button>
          )}
        </div>
      </div>

      {error && <p className={styles.error} role="alert">{error}</p>}
    </li>
  );
}
