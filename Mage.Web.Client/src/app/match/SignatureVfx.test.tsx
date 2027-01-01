import { render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import type { Ink, Primitive } from './cardVfx';
import { angleDeg, curvePath, curveSample, starPolygon, type SignatureEffect } from './signatureShapes';
import { SignatureVfx } from './SignatureVfx';

const ALL_PRIMITIVES: Primitive[] = [
  'lightning', 'fire', 'beam', 'counter', 'sweep', 'tendrils', 'growth', 'halo',
  'bounce', 'insight', 'mill', 'mind', 'ritual', 'summon', 'drain', 'claws',
];

const INK_FOR: Record<Primitive, Ink> = {
  lightning: 'red',
  fire: 'red',
  beam: 'white',
  counter: 'blue',
  sweep: 'white',
  tendrils: 'black',
  growth: 'green',
  halo: 'gold',
  bounce: 'blue',
  insight: 'blue',
  mill: 'blue',
  mind: 'void',
  ritual: 'mana',
  summon: 'gold',
  drain: 'black',
  claws: 'green',
};

describe('signatureShapes helpers', () => {
  it('computes angleDeg for cardinal directions', () => {
    expect(angleDeg({ x: 0, y: 0 }, { x: 10, y: 0 })).toBe(0);
    expect(angleDeg({ x: 0, y: 0 }, { x: 0, y: 10 })).toBe(90);
    expect(angleDeg({ x: 0, y: 0 }, { x: -10, y: 0 })).toBe(180);
  });

  it('builds a quadratic Bezier path and evaluates its endpoints and midpoint curve', () => {
    const from = { x: 0, y: 0 };
    const to = { x: 100, y: 0 };
    expect(curvePath(from, to, 0.2)).toBe('M0.0 0.0 Q50.0 20.0 100.0 0.0');
    expect(curveSample(from, to, 0.2, 0)).toEqual({ x: 0, y: 0 });
    expect(curveSample(from, to, 0.2, 1)).toEqual({ x: 100, y: 0 });
    const mid = curveSample(from, to, 0.2, 0.5);
    expect(mid.x).toBeCloseTo(50, 5);
    expect(mid.y).toBeCloseTo(10, 5);
  });

  it('generates symmetric SVG star polygon coordinates', () => {
    const pts = starPolygon(50, 20, 4, 0).split(' ');
    expect(pts).toHaveLength(8);
    expect(pts[0]).toBe('50.0,0.0');
  });
});

describe('SignatureVfx', () => {
  it.each(ALL_PRIMITIVES)('renders %s with authored SVG and target fallback without errors', (fx) => {
    const base: SignatureEffect = {
      key: 1,
      fx,
      ink: INK_FOR[fx],
      big: true,
      from: { x: 900, y: 400 },
      caster: { x: 500, y: 760 },
      targets: [{ x: 500, y: 200 }],
      spills: fx === 'mill' ? [{ at: { x: 500, y: 200 }, count: 5 }] : [],
      width: 1600,
      height: 900,
    };
    const { container, rerender } = render(<SignatureVfx effects={[base]} />);
    expect(container.querySelectorAll('svg').length).toBeGreaterThan(0);

    // Also verify graceful empty-target fallback
    rerender(<SignatureVfx effects={[{ ...base, key: 2, big: false, targets: [], spills: [] }]} />);
    expect(container.querySelectorAll('svg').length).toBeGreaterThan(0);
  });

  it.each([
    { fx: 'fire' as const, ink: 'red' as const },
    { fx: 'tendrils' as const, ink: 'black' as const },
  ])('renders unique SVG defs gradient IDs for concurrent %s effects', ({ fx, ink }) => {
    const first: SignatureEffect = {
      key: 10,
      fx,
      ink,
      big: false,
      from: { x: 900, y: 400 },
      caster: { x: 500, y: 760 },
      targets: [{ x: 500, y: 200 }],
      spills: [],
      width: 1600,
      height: 900,
    };
    const second: SignatureEffect = {
      ...first,
      key: 11,
      targets: [{ x: 700, y: 220 }],
    };
    const { container } = render(<SignatureVfx effects={[first, second]} />);
    const gradients = Array.from(container.querySelectorAll('defs linearGradient, defs radialGradient'));
    expect(gradients.length).toBeGreaterThanOrEqual(4);
    const ids = gradients.map((el) => el.getAttribute('id'));
    expect(ids.every((id) => !!id)).toBe(true);
    expect(new Set(ids).size).toBe(ids.length);
  });
});
