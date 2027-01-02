import { describe, expect, it } from 'vitest';
import { computedStats, effectiveManaCost, toStatOverlay } from './cardStats';

describe('computedStats', () => {
  it('subtracts marked damage from toughness and marks toughness down', () => {
    const stats = computedStats({
      id: 'c1',
      name: 'Centaur Courser',
      cardTypes: ['CREATURE'],
      power: '3',
      toughness: '3',
      damage: 1,
      original: { power: '3', toughness: '3' },
    });
    expect(stats).toEqual({
      power: '3',
      toughness: '3',
      effectiveToughness: '2',
      damage: 1,
      printedPower: '3',
      printedToughness: '3',
      powerTone: 'base',
      toughnessTone: 'down',
      modified: true,
      damaged: true,
    });
  });

  it('colors buffed power up and damaged toughness down independently', () => {
    const stats = computedStats({
      id: 'c2',
      name: 'Centaur Courser',
      cardTypes: ['CREATURE'],
      power: '5',
      toughness: '5',
      damage: 1,
      original: { power: '3', toughness: '3' },
    });
    expect(stats?.power).toBe('5');
    expect(stats?.effectiveToughness).toBe('4');
    expect(stats?.powerTone).toBe('up');
    expect(stats?.toughnessTone).toBe('down');
    expect(stats?.damaged).toBe(true);
    expect(stats?.modified).toBe(true);
  });

  it('falls back to originalPower and originalToughness for opponent permanents', () => {
    const stats = computedStats({
      id: 'c3',
      name: 'Grizzly Bears',
      cardTypes: ['CREATURE'],
      power: '1',
      toughness: '1',
      originalPower: { cardValue: '2', baseValue: 2 },
      originalToughness: { cardValue: '2', baseValue: 2 },
    });
    expect(stats?.powerTone).toBe('down');
    expect(stats?.toughnessTone).toBe('down');
    expect(stats?.printedPower).toBe('2');
    expect(stats?.printedToughness).toBe('2');
    expect(stats?.modified).toBe(true);
  });

  it('returns unmodified overlay as undefined', () => {
    const stats = computedStats({
      id: 'c4',
      name: 'Grizzly Bears',
      cardTypes: ['CREATURE'],
      power: '2',
      toughness: '2',
      original: { power: '2', toughness: '2' },
    });
    expect(stats?.modified).toBe(false);
    expect(toStatOverlay(stats)).toBeUndefined();
  });

  it('handles non-numeric stats gracefully', () => {
    const stats = computedStats({
      id: 'c5',
      name: 'Tarmogoyf',
      cardTypes: ['CREATURE'],
      power: '*',
      toughness: '1+*',
    });
    expect(stats?.power).toBe('*');
    expect(stats?.effectiveToughness).toBe('1+*');
    expect(stats?.powerTone).toBe('base');
    expect(stats?.toughnessTone).toBe('base');
  });
});

describe('effectiveManaCost', () => {
  it('uses server-emitted modifiedManaCostStr and does not double-apply extra tax', () => {
    const cost = effectiveManaCost({
      manaCostLeftStr: ['{2}', '{B}', '{G}'],
      modifiedManaCostStr: ['{4}', '{B}', '{G}'],
      costChange: 'increased',
    }, 2);
    expect(cost).toEqual({
      symbols: ['{4}', '{B}', '{G}'],
      baseSymbols: ['{2}', '{B}', '{G}'],
      change: 'increased',
    });
  });

  it('infers reduced/increased/changed when costChange is omitted', () => {
    expect(effectiveManaCost({
      manaCostLeftStr: ['{3}', '{R}'],
      modifiedManaCostStr: ['{2}', '{R}'],
    })?.change).toBe('reduced');

    expect(effectiveManaCost({
      manaCostLeftStr: ['{1}', '{W}'],
      modifiedManaCostStr: ['{2}', '{W}'],
    })?.change).toBe('increased');

    expect(effectiveManaCost({
      manaCostLeftStr: ['{1}', '{R}'],
      modifiedManaCostStr: ['{R}', '{R}'],
    })?.change).toBe('changed');
  });

  it('returns null when modified cost matches printed cost', () => {
    expect(effectiveManaCost({
      manaCostLeftStr: ['{1}', '{R}'],
      modifiedManaCostStr: ['{1}', '{R}'],
      costChange: 'changed',
    })).toBeNull();
  });

  it('merges extraGenericTax after {X} and replaces {0}', () => {
    expect(effectiveManaCost({ manaCostLeftStr: ['{X}', '{2}', '{R}'] }, 2)).toEqual({
      symbols: ['{X}', '{4}', '{R}'],
      baseSymbols: ['{X}', '{2}', '{R}'],
      change: 'increased',
    });
    expect(effectiveManaCost({ manaCostLeftStr: ['{X}', '{G}'] }, 2)).toEqual({
      symbols: ['{X}', '{2}', '{G}'],
      baseSymbols: ['{X}', '{G}'],
      change: 'increased',
    });
    expect(effectiveManaCost({ manaCostLeftStr: ['{0}'] }, 2)).toEqual({
      symbols: ['{2}'],
      baseSymbols: ['{0}'],
      change: 'increased',
    });
  });

  it('keeps printed cost for Savage Stomp when server omits stack-only reduction off the stack', () => {
    expect(effectiveManaCost({
      manaCostLeftStr: ['{2}', '{G}'],
    })).toBeNull();

    expect(effectiveManaCost({
      manaCostLeftStr: ['{2}', '{G}'],
      modifiedManaCostStr: ['{G}'],
      costChange: 'reduced',
    })).toEqual({
      symbols: ['{G}'],
      baseSymbols: ['{2}', '{G}'],
      change: 'reduced',
    });
  });
});
