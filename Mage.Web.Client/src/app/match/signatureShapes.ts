import type { Ink, Primitive } from './cardVfx';

/** What a signature effect needs to draw (SignatureVfx.tsx), and how long each plays. */

export interface Point {
  x: number;
  y: number;
}

export interface SignatureEffect {
  key: number;
  fx: Primitive;
  ink: Ink;
  big: boolean;
  /** where the spell was on the stack */
  from: Point;
  /** the player who cast it */
  caster: Point | null;
  /** what it hit or touched: cards, players, spells */
  targets: Point[];
  /** cards milled, per player point */
  spills: { at: Point; count: number }[];
  /** the stage's size, for the effects that cover the battlefield */
  width: number;
  height: number;
}

/** How long each primitive stays on the board (the big ones a little longer). */
export const SIGNATURE_LIFETIME: Record<Primitive, number> = {
  lightning: 900, fire: 1100, beam: 1200, counter: 1100, sweep: 1500, tendrils: 1100, growth: 1000, halo: 1300,
  bounce: 1100, insight: 1300, mill: 1400, mind: 1200, ritual: 1100, summon: 1300, drain: 1300, claws: 800,
};

export function lifetimeOf(effect: Pick<SignatureEffect, 'fx' | 'big'>): number {
  return SIGNATURE_LIFETIME[effect.fx] + (effect.big ? 300 : 0);
}

/** A small seeded random, so an effect draws the same while it plays (and tests stay stable). */
export function seeded(seed: number) {
  let state = (seed * 2654435761) >>> 0 || 1;
  return () => {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return ((state >>> 0) % 10000) / 10000;
  };
}

/** A jagged path from a to b: the bolt's main fork. */
export function lightningPath(from: Point, to: Point, seed: number, segments = 9, jitter = 34): Point[] {
  const random = seeded(seed);
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  const length = Math.hypot(dx, dy) || 1;
  // the normal, to push each joint sideways
  const nx = -dy / length;
  const ny = dx / length;
  const points: Point[] = [from];
  for (let i = 1; i < segments; i++) {
    const t = i / segments;
    const offset = (random() - 0.5) * 2 * jitter * Math.sin(Math.PI * t);
    points.push({ x: from.x + dx * t + nx * offset, y: from.y + dy * t + ny * offset });
  }
  points.push(to);
  return points;
}

/** Angle in degrees from `from` to `to`. */
export function angleDeg(from: Point, to: Point): number {
  return (Math.atan2(to.y - from.y, to.x - from.x) * 180) / Math.PI;
}

function controlPointOf(from: Point, to: Point, bend: number): Point {
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  return {
    x: (from.x + to.x) / 2 - dy * bend,
    y: (from.y + to.y) / 2 + dx * bend,
  };
}

/** SVG quadratic Bezier path bowed perpendicularly by `bend` times the chord length. */
export function curvePath(from: Point, to: Point, bend = 0.22): string {
  const ctrl = controlPointOf(from, to, bend);
  return `M${from.x.toFixed(1)} ${from.y.toFixed(1)} Q${ctrl.x.toFixed(1)} ${ctrl.y.toFixed(1)} ${to.x.toFixed(1)} ${to.y.toFixed(1)}`;
}

/** Point along the quadratic Bezier defined by `curvePath(from, to, bend)` at `t` in [0, 1]. */
export function curveSample(from: Point, to: Point, bend: number, t: number): Point {
  const ctrl = controlPointOf(from, to, bend);
  const inv = 1 - t;
  return {
    x: inv * inv * from.x + 2 * inv * t * ctrl.x + t * t * to.x,
    y: inv * inv * from.y + 2 * inv * t * ctrl.y + t * t * to.y,
  };
}

/** SVG `<polygon points="...">` string for a crisp symmetric starburst centered at (0, 0). */
export function starPolygon(outerR: number, innerR: number, points: number, rotationDeg = -90): string {
  const total = Math.max(3, points) * 2;
  const start = (rotationDeg * Math.PI) / 180;
  const step = Math.PI / Math.max(3, points);
  const coords: string[] = [];
  for (let i = 0; i < total; i++) {
    const r = i % 2 === 0 ? outerR : innerR;
    const angle = start + i * step;
    coords.push(`${(Math.cos(angle) * r).toFixed(1)},${(Math.sin(angle) * r).toFixed(1)}`);
  }
  return coords.join(' ');
}
