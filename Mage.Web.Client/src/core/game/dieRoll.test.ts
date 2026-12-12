import { describe, expect, it } from 'vitest';
import { formatPlanarResult, parseDieRoll } from './dieRoll';
import { parseChatMessage } from './gameLog';

describe('dieRoll (#486)', () => {
  it('parses a single d20 roll with source card from game chat HTML', () => {
    const entry = parseChatMessage(
      {
        messageType: 'GAME',
        message:
          "[Roll a die] <font color='#20b2aa'>You</font> rolled a d20, result: 14 (source: <font color='#FF6347' object_id='ogre-1'>Hoarding Ogre</font> [ogre])",
      },
      'k1',
    )!;
    expect(entry.icon).toBe('dice');
    expect(parseDieRoll(entry)).toEqual({
      kind: 'numerical',
      player: 'You',
      count: 1,
      sides: 20,
      results: [14],
      ignored: [],
      sourceName: 'Hoarding Ogre',
      sourceObjectId: 'ogre-1',
    });
  });

  it('parses advantage / ignored die rolls', () => {
    const entry = parseChatMessage(
      {
        messageType: 'GAME',
        message:
          "[Roll a die] <font color='#20b2aa'>Alice</font> rolled 2d20, results: [18], ignoring [4] (source: <font color='#FF6347' object_id='ogre-2'>Hoarding Ogre</font>)",
      },
      'k2',
    )!;
    expect(parseDieRoll(entry)).toEqual({
      kind: 'numerical',
      player: 'Alice',
      count: 2,
      sides: 20,
      results: [18],
      ignored: [4],
      sourceName: 'Hoarding Ogre',
      sourceObjectId: 'ogre-2',
    });
  });

  it('parses planar die rolls', () => {
    const entry = parseChatMessage(
      {
        messageType: 'GAME',
        message: "[Roll a planar die] <font color='#20b2aa'>Bob</font> rolled CHAOS",
      },
      'k3',
    )!;
    expect(entry.icon).toBe('dice');
    expect(parseDieRoll(entry)).toEqual({
      kind: 'planar',
      player: 'Bob',
      result: 'CHAOS',
      sourceName: null,
      sourceObjectId: null,
    });
    expect(formatPlanarResult('CHAOS')).toBe('Chaos');
    expect(formatPlanarResult('PLANAR')).toBe('Planeswalk');
    expect(formatPlanarResult('BLANK_ROLL')).toBe('Blank');
  });
});
