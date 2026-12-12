import type { LogEntry } from './gameLog';

export type DieRoll =
  | {
      kind: 'numerical';
      player: string;
      count: number;
      sides: number;
      results: number[];
      ignored: number[];
      sourceName: string | null;
      sourceObjectId: string | null;
    }
  | {
      kind: 'planar';
      player: string;
      result: string;
      sourceName: string | null;
      sourceObjectId: string | null;
    };

const NUMERICAL_RE =
  /^\[Roll a die\] (.+?) rolled (?:a |(\d+))d(\d+), results?: \[?([0-9,\s]+?)\]?(?:, ignoring \[?([0-9,\s]+?)\]?)?(?:\s*\(source:\s*(.+?)\))?$/;
const PLANAR_RE = /^\[Roll a planar die\] (.+?) rolled ([A-Z_]+)(?:\s*\(source:\s*(.+?)\))?$/;

function parseIntList(raw: string | undefined): number[] {
  if (!raw) return [];
  return raw
    .split(',')
    .map((part) => Number(part.trim()))
    .filter((n) => Number.isFinite(n));
}

function findSourceCard(entry: Pick<LogEntry, 'segments'>): { name: string | null; objectId: string | null } {
  // In XMage logs, "... (source: <font ...>Hoarding Ogre</font>)" puts the source card segment at the end.
  for (let i = entry.segments.length - 1; i >= 0; i--) {
    const seg = entry.segments[i];
    if (seg.kind === 'card') {
      return { name: seg.name, objectId: seg.objectId };
    }
  }
  return { name: null, objectId: null };
}

/** Parse a `[Roll a die]` or `[Roll a planar die]` game log entry into structured die-roll data. */
export function parseDieRoll(entry: Pick<LogEntry, 'tone' | 'text' | 'segments'>): DieRoll | null {
  if (entry.tone !== 'game') return null;
  const num = NUMERICAL_RE.exec(entry.text.trim());
  if (num) {
    const results = parseIntList(num[4]);
    if (results.length === 0) return null;
    const card = findSourceCard(entry);
    return {
      kind: 'numerical',
      player: num[1].trim(),
      count: num[2] ? Number(num[2]) : 1,
      sides: Number(num[3]),
      results,
      ignored: parseIntList(num[5]),
      sourceName: card.name ?? (num[6]?.trim() || null),
      sourceObjectId: card.objectId,
    };
  }
  const planar = PLANAR_RE.exec(entry.text.trim());
  if (planar) {
    const card = findSourceCard(entry);
    return {
      kind: 'planar',
      player: planar[1].trim(),
      result: planar[2],
      sourceName: card.name ?? (planar[3]?.trim() || null),
      sourceObjectId: card.objectId,
    };
  }
  return null;
}

export function formatPlanarResult(result: string): string {
  switch (result) {
    case 'CHAOS':
    case 'CHAOS_ROLL':
      return 'Chaos';
    case 'PLANAR':
    case 'PLANAR_ROLL':
      return 'Planeswalk';
    default:
      return 'Blank';
  }
}
