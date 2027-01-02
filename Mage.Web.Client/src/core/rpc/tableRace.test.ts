import { describe, expect, test } from 'vitest';
import { isBenignTableRaceError, isTableAlreadyActiveError, isTableAlreadyStartedError } from './tableRace';

describe('tableRace', () => {
  test('matches benign table lifecycle race errors (id=145, id=153)', () => {
    const activeErr = new Error('Cannot remove an active or competitive table');
    const startedErr = new Error('Table already started');
    const realErr = new Error('Database connection lost');

    expect(isTableAlreadyActiveError(activeErr)).toBe(true);
    expect(isTableAlreadyStartedError(activeErr)).toBe(false);
    expect(isBenignTableRaceError(activeErr)).toBe(true);

    expect(isTableAlreadyStartedError(startedErr)).toBe(true);
    expect(isTableAlreadyActiveError(startedErr)).toBe(false);
    expect(isBenignTableRaceError(startedErr)).toBe(true);

    expect(isBenignTableRaceError(realErr)).toBe(false);
  });
});
