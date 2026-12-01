import { useId, useMemo, useState, type KeyboardEvent, type MouseEvent } from 'react';
import type { NetworkInfo } from './swarmApi';
import styles from './EloChart.module.css';

const ANCHOR_ELO = 1000;
const FLOOR_THRESHOLD = -590;

interface RatedNetwork extends NetworkInfo {
  elo: number;
  ci: number;
  isFloor: boolean;
  lineage: string;
}

function extractLineage(label: string): string {
  const base = label.replace(/\s*\(.*\)\s*$/, '').trim();
  const match = base.match(/^(.+?)-(?:g|r)\d+$/i);
  if (match) return match[1];
  return base;
}

function shortAxisLabel(label: string, maxLen: number): string {
  const base = label.replace(/\s*\(.*\)\s*$/, '').trim();
  const compact = base.replace(/^mana-zero-tx-v2-/i, 'txv2-').replace(/^mana-zero-/i, 'mz-');
  if (compact.length <= maxLen) return compact;
  return `${compact.slice(0, maxLen - 1)}…`;
}

function niceStep(range: number, targetTicks: number): number {
  const raw = range / Math.max(1, targetTicks);
  const mag = 10 ** Math.floor(Math.log10(Math.max(1, raw)));
  const norm = raw / mag;
  if (norm <= 1.2) return 1 * mag;
  if (norm <= 2.2) return 2 * mag;
  if (norm <= 2.8) return 2.5 * mag;
  if (norm <= 5.5) return 5 * mag;
  return 10 * mag;
}

function buildNiceTicks(minVal: number, maxVal: number, targetCount: number): { min: number; max: number; ticks: number[] } {
  const span = Math.max(80, maxVal - minVal);
  const step = niceStep(span, targetCount);
  const min = Math.floor(minVal / step) * step;
  const max = Math.ceil(maxVal / step) * step;
  const ticks: number[] = [];
  for (let v = min; v <= max + step * 0.001; v += step) {
    ticks.push(Math.round(v));
  }
  return { min, max, ticks };
}

function selectXTickIndices(items: RatedNetwork[], xFor: (i: number) => number, minGapPx: number): number[] {
  const n = items.length;
  if (n === 0) return [];
  if (n === 1) return [0];
  if (n === 2) return [0, 1];

  const chosen: number[] = [0];
  const lastX = xFor(n - 1);

  // Candidate milestones: lineage transitions first, then regular scan
  const transitions = new Set<number>();
  for (let i = 1; i < n - 1; i++) {
    if (items[i].lineage !== items[i - 1].lineage) {
      transitions.add(i);
    }
  }

  let lastPickedX = xFor(0);
  for (let i = 1; i < n - 1; i++) {
    const x = xFor(i);
    const fitsLeft = x - lastPickedX >= minGapPx;
    const fitsRight = lastX - x >= minGapPx * 0.85;
    if (fitsLeft && fitsRight) {
      // Prefer a nearby lineage transition within the next few indices if available
      let pick = i;
      for (let j = i; j < Math.min(n - 1, i + 4); j++) {
        if (transitions.has(j) && lastX - xFor(j) >= minGapPx * 0.85) {
          pick = j;
          break;
        }
      }
      chosen.push(pick);
      lastPickedX = xFor(pick);
      i = pick;
    }
  }

  chosen.push(n - 1);
  return chosen;
}

export interface EloChartProps {
  networks: NetworkInfo[];
  compact?: boolean;
}

/**
 * Interactive Archbench Elo chart across network generations.
 * Uses a split floor lane when clamped 0-win (-600 Elo) points are present so active progress
 * remains legible without hiding any network.
 */
export function EloChart({ networks, compact = false }: EloChartProps) {
  const gradId = useId();
  const [selectedLineage, setSelectedLineage] = useState<string>('all');
  const [scaleMode, setScaleMode] = useState<'split' | 'linear'>('split');
  const [activeIndex, setActiveIndex] = useState<number | null>(null);

  const allRated = useMemo<RatedNetwork[]>(() => {
    return [...networks]
      .filter((n) => n.bench_elo !== null && n.bench_games > 0)
      .sort((a, b) => a.created - b.created || a.label.localeCompare(b.label))
      .map((n) => {
        const elo = n.bench_elo as number;
        const ci = n.bench_ci95 ?? 0;
        return {
          ...n,
          elo,
          ci,
          isFloor: elo <= FLOOR_THRESHOLD && ci === 0,
          lineage: extractLineage(n.label),
        };
      });
  }, [networks]);

  const lineages = useMemo(() => {
    const counts = new Map<string, number>();
    for (const item of allRated) {
      counts.set(item.lineage, (counts.get(item.lineage) ?? 0) + 1);
    }
    return [...counts.entries()].filter(([, count]) => count >= 2);
  }, [allRated]);

  const effectiveLineage =
    selectedLineage !== 'all' && lineages.some(([name]) => name === selectedLineage) ? selectedLineage : 'all';

  const series = useMemo(() => {
    if (effectiveLineage === 'all') return allRated;
    return allRated.filter((n) => n.lineage === effectiveLineage);
  }, [allRated, effectiveLineage]);

  if (allRated.length === 0) {
    return <p className={styles.empty}>No Archbench ratings recorded yet.</p>;
  }

  const hasFloorPoints = series.some((n) => n.isFloor);
  const nonFloorPoints = series.filter((n) => !n.isFloor);
  const useSplitFloor = hasFloorPoints && nonFloorPoints.length > 0 && scaleMode === 'split';

  // Wide responsive SVG coordinate space; never capped by max-height so it spans full zone width.
  const w = compact ? 520 : 780;
  const h = compact ? 228 : 272;
  const padL = compact ? 48 : 54;
  const padR = 20;
  const padT = 20;
  const padB = 34;
  const floorBandH = useSplitFloor ? 38 : 0;
  const mainBottom = h - padB - floorBandH;
  const floorY = h - padB - 12;
  const plotW = w - padL - padR;
  const mainH = Math.max(88, mainBottom - padT);

  const yDomainValues = useSplitFloor ? nonFloorPoints.map((n) => n.elo) : series.map((n) => n.elo);
  const rawMin = Math.min(...yDomainValues, ANCHOR_ELO);
  const rawMax = Math.max(...yDomainValues, ANCHOR_ELO + 50);
  const { min: minElo, max: maxElo, ticks: yTicks } = buildNiceTicks(rawMin - 20, rawMax + 25, compact ? 4 : 5);
  const ySpan = Math.max(50, maxElo - minElo);

  const xFor = (i: number) =>
    series.length === 1 ? padL + plotW / 2 : padL + (i / (series.length - 1)) * plotW;

  const yForMain = (elo: number) => padT + ((maxElo - elo) / ySpan) * mainH;
  const yForPoint = (n: RatedNetwork) => (useSplitFloor && n.isFloor ? floorY : yForMain(n.elo));

  // Build path segments: solid sage between active points; muted dashed connectors into floor lane
  const activeSegments: string[] = [];
  const floorConnectors: Array<{ x1: number; y1: number; x2: number; y2: number }> = [];
  let currentRun: string[] = [];

  for (let i = 0; i < series.length; i++) {
    const pt = series[i];
    const x = xFor(i);
    const y = yForPoint(pt);

    if (useSplitFloor && pt.isFloor) {
      if (currentRun.length > 1) {
        activeSegments.push(currentRun.join(' '));
      }
      currentRun = [];
      if (i > 0 && !series[i - 1].isFloor) {
        floorConnectors.push({ x1: xFor(i - 1), y1: yForPoint(series[i - 1]), x2: x, y2: y });
      }
      if (i < series.length - 1 && !series[i + 1].isFloor) {
        floorConnectors.push({ x1: x, y1: y, x2: xFor(i + 1), y2: yForPoint(series[i + 1]) });
      }
    } else {
      currentRun.push(`${x.toFixed(1)},${y.toFixed(1)}`);
    }
  }
  if (currentRun.length > 1) {
    activeSegments.push(currentRun.join(' '));
  }

  // Running peak Elo frontier across non-floor points
  const peakPoints: string[] = [];
  let runningMax = -Infinity;
  for (let i = 0; i < series.length; i++) {
    const pt = series[i];
    if (pt.isFloor && runningMax === -Infinity) continue;
    if (!pt.isFloor && pt.elo > runningMax) {
      runningMax = pt.elo;
    }
    if (runningMax > -Infinity) {
      peakPoints.push(`${xFor(i).toFixed(1)},${yForMain(runningMax).toFixed(1)}`);
    }
  }

  // Subtle area fill under the main continuous path when not fragmented by floor gaps
  const fullLinearPoints = series.map((n, i) => `${xFor(i).toFixed(1)},${yForPoint(n).toFixed(1)}`).join(' ');
  const areaPath =
    !useSplitFloor && series.length > 1
      ? `M ${xFor(0).toFixed(1)},${mainBottom.toFixed(1)} L ${series
          .map((n, i) => `${xFor(i).toFixed(1)},${yForPoint(n).toFixed(1)}`)
          .join(' L ')} L ${xFor(series.length - 1).toFixed(1)},${mainBottom.toFixed(1)} Z`
      : null;

  const anchorY = yForMain(ANCHOR_ELO);
  const anchorInRange = ANCHOR_ELO >= minElo && ANCHOR_ELO <= maxElo;
  const xTickIndices = selectXTickIndices(series, xFor, compact ? 116 : 124);
  const dotRadius = series.length > 36 ? 3 : series.length > 16 ? 3.5 : 4.5;

  // Readout defaults to the latest rated network (and shows hovered network on scrub)
  const clampedActive = activeIndex !== null && activeIndex < series.length ? activeIndex : null;
  const inspectedIndex = clampedActive ?? series.length - 1;
  const inspected = series[inspectedIndex];
  const peakNet = series.reduce((best, cur) => (cur.elo > best.elo ? cur : best), series[0]);
  const deltaAnchor = inspected.elo - ANCHOR_ELO;

  function handlePointerMove(e: MouseEvent<SVGSVGElement>) {
    if (series.length === 0) return;
    const rect = e.currentTarget.getBoundingClientRect();
    if (rect.width <= 0) return;
    const relX = ((e.clientX - rect.left) / rect.width) * w;
    if (series.length === 1) {
      setActiveIndex(0);
      return;
    }
    const ratio = Math.max(0, Math.min(1, (relX - padL) / plotW));
    const idx = Math.round(ratio * (series.length - 1));
    setActiveIndex(idx);
  }

  function handleKeyDown(e: KeyboardEvent<HTMLDivElement>) {
    if (series.length <= 1) return;
    if (e.key === 'ArrowRight') {
      e.preventDefault();
      setActiveIndex((prev) => (prev === null ? series.length - 1 : Math.min(series.length - 1, prev + 1)));
    } else if (e.key === 'ArrowLeft') {
      e.preventDefault();
      setActiveIndex((prev) => (prev === null ? Math.max(0, series.length - 2) : Math.max(0, prev - 1)));
    } else if (e.key === 'Home') {
      e.preventDefault();
      setActiveIndex(0);
    } else if (e.key === 'End') {
      e.preventDefault();
      setActiveIndex(series.length - 1);
    } else if (e.key === 'Escape') {
      setActiveIndex(null);
    }
  }

  return (
    <div className={styles.wrap}>
      {!compact && (lineages.length > 1 || hasFloorPoints) && (
        <div className={styles.controls}>
          {lineages.length > 1 ? (
            <div className={styles.filterGroup} role="group" aria-label="Filter network lineage">
              <button
                type="button"
                className={effectiveLineage === 'all' ? `${styles.filterBtn} ${styles.filterBtnActive}` : styles.filterBtn}
                onClick={() => {
                  setSelectedLineage('all');
                  setActiveIndex(null);
                }}
              >
                All <span className={styles.filterCount}>{allRated.length}</span>
              </button>
              {lineages.map(([name, count]) => (
                <button
                  key={name}
                  type="button"
                  className={effectiveLineage === name ? `${styles.filterBtn} ${styles.filterBtnActive}` : styles.filterBtn}
                  onClick={() => {
                    setSelectedLineage(name);
                    setActiveIndex(null);
                  }}
                >
                  {name} <span className={styles.filterCount}>{count}</span>
                </button>
              ))}
            </div>
          ) : (
            <span />
          )}

          {hasFloorPoints && nonFloorPoints.length > 0 && (
            <div className={styles.filterGroup} role="group" aria-label="Vertical scale mode">
              <button
                type="button"
                className={scaleMode === 'split' ? `${styles.filterBtn} ${styles.filterBtnActive}` : styles.filterBtn}
                onClick={() => setScaleMode('split')}
              >
                Split 0-win floor
              </button>
              <button
                type="button"
                className={scaleMode === 'linear' ? `${styles.filterBtn} ${styles.filterBtnActive}` : styles.filterBtn}
                onClick={() => setScaleMode('linear')}
              >
                Linear scale
              </button>
            </div>
          )}
        </div>
      )}

      <div className={styles.readout} aria-live="polite">
        <div className={styles.readoutMain}>
          <span className={styles.readoutTag}>{clampedActive !== null ? 'Selected' : 'Latest'}</span>
          <span className={styles.readoutLabel}>{inspected.label}</span>
          <span
            className={
              inspected.status === 'promoted'
                ? `${styles.readoutStatus} ${styles.statusPromoted}`
                : inspected.status === 'rejected'
                  ? `${styles.readoutStatus} ${styles.statusRejected}`
                  : styles.readoutStatus
            }
          >
            {inspected.status}
          </span>
        </div>
        <div className={styles.readoutMetrics}>
          <span className={styles.readoutElo}>
            {inspected.isFloor
              ? '-600 Elo (0 wins)'
              : `${Math.round(inspected.elo)} +/- ${Math.round(inspected.ci)} Elo`}
          </span>
          {!inspected.isFloor && (
            <span className={deltaAnchor >= 0 ? styles.readoutDeltaPos : styles.readoutDeltaNeg}>
              {deltaAnchor >= 0 ? '+' : ''}
              {Math.round(deltaAnchor)} vs host@s6
            </span>
          )}
          <span className={styles.readoutMeta}>
            {inspected.bench_games}g
            {inspected.anchors.length > 0 && !compact
              ? ` · ${inspected.anchors.map((a) => `${a.opponent} ${a.wins}-${a.draws}-${a.losses}`).join(', ')}`
              : ''}
          </span>
        </div>
      </div>

      <div
        className={styles.plotShell}
        tabIndex={0}
        onKeyDown={handleKeyDown}
        onBlur={() => setActiveIndex(null)}
        aria-label="Interactive Archbench Elo chart. Use left and right arrow keys to inspect generations."
      >
        <svg
          viewBox={`0 0 ${w} ${h}`}
          className={styles.svg}
          role="img"
          aria-label="Archbench Elo over network generations"
          onMouseMove={handlePointerMove}
          onMouseLeave={() => setActiveIndex(null)}
        >
          <defs>
            <linearGradient id={gradId} x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="var(--sage)" stopOpacity="0.18" />
              <stop offset="100%" stopColor="var(--sage)" stopOpacity="0" />
            </linearGradient>
          </defs>

          {/* Horizontal Y-axis gridlines */}
          {yTicks.map((t) => {
            const y = yForMain(t);
            const isAnchor = t === ANCHOR_ELO;
            return (
              <g key={t}>
                <line
                  x1={padL}
                  x2={w - padR}
                  y1={y}
                  y2={y}
                  stroke={isAnchor ? 'var(--ink-faint)' : 'var(--ink-ghost)'}
                  strokeWidth={isAnchor ? 1.25 : 1}
                  strokeDasharray={isAnchor ? '4 4' : undefined}
                />
                <text
                  x={padL - 8}
                  y={y + 4}
                  textAnchor="end"
                  fill={isAnchor ? 'var(--ink-soft)' : 'var(--ink-dim)'}
                  fontSize="11"
                  fontWeight={isAnchor ? 600 : 400}
                >
                  {t}
                </text>
              </g>
            );
          })}

          {/* Dedicated host@s6 = 1000 anchor reference line & collision-free left label */}
          {anchorInRange && (
            <g>
              {!yTicks.includes(ANCHOR_ELO) && (
                <line
                  x1={padL}
                  x2={w - padR}
                  y1={anchorY}
                  y2={anchorY}
                  stroke="var(--ink-faint)"
                  strokeWidth="1.25"
                  strokeDasharray="4 4"
                />
              )}
              <rect
                x={padL + 4}
                y={anchorY - 19}
                width={94}
                height={15}
                rx={4}
                fill="var(--mat-900)"
                fillOpacity="0.82"
              />
              <text
                x={padL + 9}
                y={anchorY - 8}
                textAnchor="start"
                fill="var(--ink-soft)"
                fontSize="11"
                fontWeight="600"
              >
                host@s6 = 1000
              </text>
            </g>
          )}

          {/* Split floor band separator & label */}
          {useSplitFloor && (
            <g>
              <line
                x1={padL}
                x2={w - padR}
                y1={mainBottom + 10}
                y2={mainBottom + 10}
                stroke="var(--ink-ghost)"
                strokeDasharray="2 4"
              />
              <text x={padL - 8} y={floorY + 4} textAnchor="end" fill="var(--ink-dim)" fontSize="11">
                -600
              </text>
              <text x={w - padR - 4} y={floorY + 4} textAnchor="end" fill="var(--ink-dim)" fontSize="10.5">
                0-win floor
              </text>
            </g>
          )}

          {/* Subtle area wash in linear mode */}
          {areaPath && <path d={areaPath} fill={`url(#${gradId})`} />}

          {/* Running peak Elo frontier */}
          {peakPoints.length > 1 && series.length > 4 && (
            <polyline
              fill="none"
              stroke="var(--ink-soft)"
              strokeOpacity="0.45"
              strokeWidth="1.25"
              strokeDasharray="3 3"
              points={peakPoints.join(' ')}
            />
          )}

          {/* Muted dashed drops into the 0-win floor lane */}
          {floorConnectors.map((seg, idx) => (
            <line
              key={idx}
              x1={seg.x1}
              y1={seg.y1}
              x2={seg.x2}
              y2={seg.y2}
              stroke="var(--ink-faint)"
              strokeOpacity="0.45"
              strokeWidth="1"
              strokeDasharray="2 3"
            />
          ))}

          {/* Main progression polylines */}
          {useSplitFloor
            ? activeSegments.map((pts, idx) => (
                <polyline
                  key={idx}
                  fill="none"
                  stroke="var(--sage)"
                  strokeWidth="2"
                  strokeLinejoin="round"
                  strokeLinecap="round"
                  points={pts}
                />
              ))
            : series.length > 1 && (
                <polyline
                  fill="none"
                  stroke="var(--sage)"
                  strokeWidth="2"
                  strokeLinejoin="round"
                  strokeLinecap="round"
                  points={fullLinearPoints}
                />
              )}

          {/* Active crosshair & 95% CI whisker */}
          {(() => {
            const cx = xFor(inspectedIndex);
            const cy = yForPoint(inspected);
            const ciTop = !inspected.isFloor && inspected.ci > 0 ? Math.max(padT, yForMain(inspected.elo + inspected.ci)) : null;
            const ciBot =
              !inspected.isFloor && inspected.ci > 0 ? Math.min(mainBottom, yForMain(inspected.elo - inspected.ci)) : null;
            return (
              <g pointerEvents="none">
                {clampedActive !== null && (
                  <line
                    x1={cx}
                    x2={cx}
                    y1={padT}
                    y2={useSplitFloor ? floorY + 6 : mainBottom}
                    stroke="var(--ink-faint)"
                    strokeWidth="1"
                  />
                )}
                {ciTop !== null && ciBot !== null && (
                  <g stroke="var(--ink-soft)" strokeWidth="1.5" strokeOpacity="0.7">
                    <line x1={cx} x2={cx} y1={ciTop} y2={ciBot} />
                    <line x1={cx - 4} x2={cx + 4} y1={ciTop} y2={ciTop} />
                    <line x1={cx - 4} x2={cx + 4} y1={ciBot} y2={ciBot} />
                  </g>
                )}
                <circle
                  cx={cx}
                  cy={cy}
                  r={dotRadius + 3}
                  fill="none"
                  stroke="var(--ink-strong)"
                  strokeWidth="1.75"
                />
              </g>
            );
          })()}

          {/* Data points */}
          {series.map((n, i) => {
            const cx = xFor(i);
            const cy = yForPoint(n);
            const isPromoted = n.status === 'promoted';
            const isRejected = n.status === 'rejected';
            const fill = n.isFloor
              ? 'var(--mat-900)'
              : isRejected
                ? 'var(--mat-900)'
                : isPromoted
                  ? 'var(--sage)'
                  : n.status === 'superseded'
                    ? 'var(--ink-soft)'
                    : 'var(--sage)';
            const stroke = n.isFloor
              ? 'var(--ink-faint)'
              : isRejected
                ? 'var(--danger-text)'
                : isPromoted
                  ? 'var(--ink-strong)'
                  : 'var(--mat-900)';
            const r = isPromoted ? dotRadius + 1 : dotRadius;

            return (
              <circle
                key={n.sha256}
                cx={cx}
                cy={cy}
                r={r}
                fill={fill}
                stroke={stroke}
                strokeWidth={isPromoted || isRejected || n.isFloor ? 1.5 : 1}
              >
                <title>
                  {n.label}: {Math.round(n.elo)} +/- {Math.round(n.ci)} Elo ({n.bench_games}g)
                </title>
              </circle>
            );
          })}

          {/* Thinned, non-overlapping X-axis tick labels */}
          {xTickIndices.map((idx) => {
            const n = series[idx];
            const cx = xFor(idx);
            const anchor =
              series.length === 1 ? 'middle' : idx === 0 ? 'start' : idx === series.length - 1 ? 'end' : 'middle';
            const tickBaseY = useSplitFloor ? floorY + 8 : mainBottom;
            return (
              <g key={`x-${n.sha256}`}>
                <line x1={cx} x2={cx} y1={tickBaseY} y2={tickBaseY + 5} stroke="var(--ink-faint)" strokeWidth="1" />
                <text
                  x={cx}
                  y={h - 6}
                  textAnchor={anchor}
                  fill="var(--ink-dim)"
                  fontSize="11"
                >
                  {shortAxisLabel(n.label, compact ? 15 : 18)}
                </text>
              </g>
            );
          })}
        </svg>
      </div>

      {!compact && (
        <div className={styles.legend}>
          <div className={styles.legendItems}>
            <span className={styles.legendItem}>
              <span className={styles.swatchLine} aria-hidden="true" />
              Generation Elo
            </span>
            {peakPoints.length > 1 && series.length > 4 && (
              <span className={styles.legendItem}>
                <span className={styles.swatchPeak} aria-hidden="true" />
                Running best ({Math.round(peakNet.elo)} Elo)
              </span>
            )}
            <span className={styles.legendItem}>
              <span className={styles.swatchPromoted} aria-hidden="true" />
              Promoted
            </span>
            <span className={styles.legendItem}>
              <span className={styles.swatchRejected} aria-hidden="true" />
              Rejected
            </span>
            {hasFloorPoints && (
              <span className={styles.legendItem}>
                <span className={styles.swatchFloor} aria-hidden="true" />
                0-win floor (-600)
              </span>
            )}
          </div>
          <span>Hover or use arrow keys to inspect CI95</span>
        </div>
      )}
    </div>
  );
}
