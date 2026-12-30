import { describe, expect, test } from 'vitest';
import { formatLadderOpponent, isInternalOpponentId, opponentName } from './opponentName';

describe('opponentName', () => {
  test('the face found for the game wins', () => {
    expect(opponentName('Rival 2', 'limited:86e535e4')).toBe('Rival 2');
  });
  test('a roster id the roster no longer lists still reads as a name', () => {
    expect(opponentName(undefined, 'kraul-scout')).toBe('kraul-scout');
  });
  test("a mode's run id is never printed (#145)", () => {
    expect(opponentName(undefined, 'limited:86e535e4-6448-4f07-896c-8a32906fa700')).toBeNull();
    expect(opponentName('', 'gauntlet:week-44')).toBeNull();
  });
  test('raw ladder bot slugs are suppressed when no resolved name is found', () => {
    expect(opponentName(undefined, 'commander-signature-s5')).toBeNull();
    expect(opponentName(undefined, 'bot-ember-commander')).toBeNull();
    expect(opponentName(undefined, 'standard-meta-azorius-s7')).toBeNull();
    expect(opponentName("Lord Cassian (The Queen's Court)", 'commander-signature-s5')).toBe("Lord Cassian (The Queen's Court)");
    expect(isInternalOpponentId('commander-signature-s5')).toBe(true);
    expect(isInternalOpponentId('kraul-scout')).toBe(false);
  });
});

describe('formatLadderOpponent', () => {
  test('includes the deck name when distinct from the persona name', () => {
    expect(formatLadderOpponent({ name: 'Lord Cassian', deckName: "The Queen's Court" })).toBe("Lord Cassian (The Queen's Court)");
  });
  test('omits duplicate or missing deck names', () => {
    expect(formatLadderOpponent({ name: 'Kira', deckName: 'Kira' })).toBe('Kira');
    expect(formatLadderOpponent({ name: 'Kira' })).toBe('Kira');
    expect(formatLadderOpponent({ deckName: 'Boros Convoke' })).toBe('Boros Convoke');
    expect(formatLadderOpponent(null)).toBe('');
  });
});
