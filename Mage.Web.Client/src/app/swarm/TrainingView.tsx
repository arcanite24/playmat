import { useQuery } from '@tanstack/react-query';
import { ArrowRight } from 'lucide-react';
import { Link } from 'react-router-dom';
import { formatUnixAge, roundProgress, swarmPublic } from './swarmApi';
import s from './SwarmScreen.module.css';
import t from './TrainingView.module.css';

type Loss = { policy: number; value: number; accuracy: number };
type Coverage = { unique: number; eligible: number; rounds: number; learners: number; focused: number };
type Checkpoint = Loss & {
  round: number;
  parent: string | null;
  members: [number, number][];
  coverage: Coverage | null;
};
const phases = {
  publish_selfplay: 'Preparing self-play',
  wait_selfplay: 'Collecting games',
  train: 'Training',
  publish_eval: 'Preparing evaluation',
  wait_eval: 'Evaluating',
};
type Snapshot = {
  updated: number;
  gen: number;
  champion: number;
  phase: keyof typeof phases;
  gate: number;
  history: Checkpoint[];
  worker: {
    jobs: number | null;
    rate: number | null;
    outcomes: number;
    releases: number;
    failures: number;
    load?: number;
    used?: number;
    total?: number;
    temp?: number;
  };
  comparison: {
    models: Record<string, Loss>;
    held: number;
    coverage: Coverage | null;
    phase: string | null;
    arm: string | null;
    decision: string | null;
    matches: { name: string; games: number; score: number | null }[];
  };
};

async function training(): Promise<Snapshot> {
  const response = await fetch('/mana-training.json', { cache: 'no-store' });
  if (!response.ok) throw new Error('Training report unavailable');
  const data = await response.json();
  if (data?.version !== 1 || !data.worker || !data.comparison || !Array.isArray(data.history))
    throw new Error('Training report format changed');
  return data;
}

const pct = (n: number) => (100 * n).toFixed(1) + '%';
const count = (n: number) => n.toLocaleString('en-US');

function Trend({ history, field, label }: { history: Checkpoint[]; field: 'policy' | 'value'; label: string }) {
  const values = history.map((row) => row[field]);
  const min = Math.min(...values),
    max = Math.max(...values);
  const points = values.map((v, i) => [8 + (284 * i) / (values.length - 1), 80 - (70 * (v - min)) / (max - min || 1)]);
  return (
    <figure className={t.trend}>
      <figcaption>
        {label} <strong>{values[values.length - 1].toFixed(5)}</strong>
      </figcaption>
      <svg viewBox="0 0 348 108" role="img" aria-label={label + ' by round. Exact values in checkpoint history.'}>
        {[10, 45, 80].map((y) => (
          <path key={y} d={'M8 ' + y + 'h284'} stroke="var(--ink-ghost)" />
        ))}
        <polyline fill="none" stroke="currentColor" strokeWidth="2" points={points.map((p) => p.join(',')).join(' ')} />
        {points.map(([x, y], i) => (
          <circle key={x} cx={x} cy={y} r={i === points.length - 1 ? 4 : 2.6} fill="currentColor">
            <title>
              r{history[i].round} · {values[i].toFixed(6)}
            </title>
          </circle>
        ))}
        <text x="301" y="14">
          {max.toFixed(4)}
        </text>
        <text x="301" y="84">
          {min.toFixed(4)}
        </text>
        <text x="8" y="102">
          r{history[0].round}
        </text>
        <text x="292" textAnchor="end" y="102">
          r{history[history.length - 1].round}
        </text>
      </svg>
    </figure>
  );
}

function Results({ models }: { models: Record<string, Loss> }) {
  return (
    <table className={t.results}>
      <thead>
        <tr>
          <th>Model</th>
          <th>Policy loss</th>
          <th>Value loss</th>
          <th>Non-quick accuracy</th>
        </tr>
      </thead>
      <tbody>
        {Object.entries(models).map(([name, row]) => (
          <tr key={name}>
            <th scope="row">{name}</th>
            <td>{row.policy.toFixed(6)}</td>
            <td>{row.value.toFixed(6)}</td>
            <td>{pct(row.accuracy)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export function TrainingView() {
  const report = useQuery({ queryKey: ['swarm', 'training'], queryFn: training, refetchInterval: 60000, retry: 1 });
  const status = useQuery({
    queryKey: ['swarm', 'status'],
    queryFn: () => swarmPublic.status(),
    refetchInterval: 30000,
  });
  const gates = useQuery({ queryKey: ['swarm', 'gates'], queryFn: () => swarmPublic.gates(), refetchInterval: 30000 });
  const data = report.data;
  if (!data)
    return (
      <section className={s.zone} aria-live="polite">
        <h2 className={s.sectionTitle}>Training</h2>
        {report.isError ? (
          <p>
            Training report unavailable.{' '}
            <button className={s.btnSecondary} onClick={() => void report.refetch()}>
              Retry
            </button>
          </p>
        ) : (
          <p>Loading checkpoints…</p>
        )}
      </section>
    );
  const { history, comparison: exp, worker: w } = data;
  const sampledAt = Math.max(report.dataUpdatedAt, status.dataUpdatedAt, gates.dataUpdatedAt) / 1000;
  const stale = report.isError || sampledAt - data.updated > 300;
  const rounds = gates.data?.filter((g) => g.project === 'phase8-gate' && g.run === 'txv3') ?? [];
  const gate = rounds.find((g) => g.id === data.gate);
  const active = status.data?.active_round;
  const current =
    active && active.round === data.gen && active.run === 'txv3' && active.project.startsWith('phase8') ? active : null;
  const progress = current && roundProgress(current.units);
  const hours =
    current && progress?.done && current.created
      ? (((sampledAt - current.created) / 3600) * (progress.total - progress.done)) / progress.done
      : 0;
  const last = history[history.length - 1];
  const coverage = last?.coverage ?? exp.coverage;
  const promotions = rounds.filter((g) => g.status === 'promoted').sort((a, b) => a.round - b.round);
  return (
    <div className={t.training}>
      <section className={s.zoneFilled} aria-label="Campaign">
        <div className={s.sectionHead}>
          <h2 className={s.sectionTitle}>
            {phases[data.phase] ?? 'Round'} r{data.gen} · Champion g{data.champion}
          </h2>
          <span className={s.quiet} role="status">
            {stale ? 'Stale report · ' : 'Updated '}
            {formatUnixAge(data.updated)}
          </span>
        </div>
        {gate && (
          <div className={t.line}>
            <strong>
              Gate {gate.id} · {gate.held ? 'held' : gate.status}
            </strong>
            <span>
              {gate.wins} wins · {gate.draws} draws · {gate.losses} losses
            </span>
            <span>
              {gate.elo > 0 ? '+' : ''}
              {gate.elo.toFixed(1)} Elo vs g{data.champion}
            </span>
          </div>
        )}
        {current && progress && (
          <>
            <div
              className={s.progressTrack}
              role="progressbar"
              aria-label="Round progress"
              aria-valuenow={progress.pct}
            >
              <div className={s.progressFill} style={{ width: progress.pct + '%' }} />
            </div>
            <div className={t.line}>
              <span>
                {current.id === gate?.round_id ? 'Gate' : current.project.includes('bench') ? 'Benchmark' : 'Round'} ·{' '}
                {current.games} games · {progress.done} of {progress.total} units
              </span>
              {hours > 0 && !stale && !gate?.held && (
                <span>
                  About {hours < 1 ? Math.ceil(hours * 60) + ' min' : hours.toFixed(1) + ' h'} left at this round’s
                  average pace
                </span>
              )}
            </div>
          </>
        )}
        <div className={s.sectionHead}>
          <span>
            {promotions.length
              ? 'Promotions · ' + promotions.map((g) => 'g' + g.round).join(' → ')
              : 'Promotion history in Networks & Gates'}
          </span>
          <Link className={s.sectionLink} to="/swarm/networks">
            Networks &amp; Gates <ArrowRight size={16} />
          </Link>
        </div>
      </section>
      <div className={t.columns}>
        <section className={s.zone} aria-label="Training losses">
          <h2 className={s.sectionTitle}>Checkpoint losses</h2>
          {history.length > 1 ? (
            <div className={t.plots}>
              <Trend history={history} field="policy" label="Policy cross-entropy" />
              <Trend history={history} field="value" label="Value log loss" />
            </div>
          ) : (
            <p>Waiting for two checkpoints.</p>
          )}
          <p className={s.quiet}>
            Lower is better. Each moving-average model uses its round’s holdout, so changes in the games can move both
            lines.
          </p>
          {last?.members.length > 0 && (
            <span>
              r{last.round} blend ·{' '}
              {last.members.map(([r, v]) => 'r' + r + ' (' + Math.round(100 * v) + '%)').join(' + ')}
            </span>
          )}
          <details>
            <summary>Checkpoint history and parents</summary>
            <p className={s.quiet}>
              Blends list contributing rounds. A dash means the training parent was not recorded.
            </p>
            <table className={t.results}>
              <thead>
                <tr>
                  <th>Round</th>
                  <th>Parent or blend</th>
                  <th>Policy</th>
                  <th>Value</th>
                </tr>
              </thead>
              <tbody>
                {[...history].reverse().map((r) => (
                  <tr key={r.round}>
                    <th>r{r.round}</th>
                    <td>
                      {r.members.length ? r.members.map(([round]) => 'r' + round).join(' + ') : (r.parent ?? '—')}
                    </td>
                    <td>{r.policy.toFixed(5)}</td>
                    <td>{r.value.toFixed(5)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </details>
        </section>
        <section className={s.zone} aria-label="Training resources">
          <h2 className={s.sectionTitle}>Training host</h2>
          <dl className={t.stats}>
            <dt>GPU sample</dt>
            <dd>{w.load == null ? 'Unavailable' : w.load + '% · ' + Math.round(w.temp ?? 0) + ' °C'}</dd>
            {w.total && (
              <>
                <dt>GPU memory</dt>
                <dd>
                  {((w.used ?? 0) / 1024).toFixed(1)} / {Math.round(w.total / 1024)} GiB
                </dd>
              </>
            )}
            <dt>Last assignment</dt>
            <dd>{w.jobs ?? '—'} jobs</dd>
            <dt>Last clean run</dt>
            <dd>{w.rate ?? '—'} games/h</dd>
            <dt>Last {w.outcomes} outcomes</dt>
            <dd>
              {w.releases} released · {w.failures} failed
            </dd>
          </dl>
          {coverage && (
            <>
              <h3 className={s.cardTitle}>Replay · {last?.coverage ? 'r' + last.round : 'r65 balanced trial'}</h3>
              <p>
                {count(coverage.unique)} unique decisions from {coverage.rounds} rounds and {coverage.learners}{' '}
                learners.
              </p>
              <p className={s.quiet}>
                {pct(coverage.unique / coverage.eligible)} of eligible decisions used · {count(coverage.focused)} from
                focused decks
              </p>
            </>
          )}
        </section>
      </div>
      <section className={s.zone} aria-label="Experiments">
        <div className={s.sectionHead}>
          <h2 className={s.sectionTitle}>r65 replay comparison</h2>
          <span>
            {exp.decision === 'review'
              ? 'Ready for review'
              : exp.decision === 'retain-champion'
                ? 'Keep champion'
                : exp.decision === 'confirm'
                  ? 'Confirming result'
                  : exp.matches.length
                    ? 'Matches in progress'
                    : gate?.id === 77 && gate.status === 'running'
                      ? 'Awaiting gate 77'
                      : 'Matches queued'}
          </span>
        </div>
        <p>
          All models use the same {count(exp.held)} held-out decisions. Head-to-head games test playing strength
          separately.
        </p>
        <Results models={exp.models} />
        {exp.matches.map((m) => (
          <div className={t.line} key={m.name}>
            <strong>{m.name}</strong>
            <span>
              {m.games} games · {m.score == null ? 'Pending' : pct(m.score) + ' score'}
            </span>
          </div>
        ))}
        <p className={s.quiet}>
          Six follow-up experiments ·{' '}
          {exp.phase === 'screen'
            ? 'Queued after the match comparison'
            : [exp.phase, exp.arm].filter(Boolean).join(' · ') || 'No report'}
        </p>
      </section>
    </div>
  );
}
