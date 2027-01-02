const BENIGN_TABLE_RACE_RE = /cannot remove an active or competitive table|table already started/i;

/** True for expected table lifecycle race errors (e.g. closing or starting a table that just transitioned). */
export function isBenignTableRaceError(err: unknown): boolean {
  const message = err instanceof Error ? err.message : String(err ?? '');
  return BENIGN_TABLE_RACE_RE.test(message);
}

/** True when a tableRemove call failed because the match had already started. */
export function isTableAlreadyActiveError(err: unknown): boolean {
  const message = err instanceof Error ? err.message : String(err ?? '');
  return /cannot remove an active or competitive table/i.test(message);
}

/** True when a matchStart call failed because another click or player already started the table. */
export function isTableAlreadyStartedError(err: unknown): boolean {
  const message = err instanceof Error ? err.message : String(err ?? '');
  return /table already started/i.test(message);
}
