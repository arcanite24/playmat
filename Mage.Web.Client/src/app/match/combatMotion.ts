import type { HitWeight } from '../../core/game/combatStrikes';

/**
 * How combat moves (#413), on the cards themselves with the Web Animations API: translate, scale and rotate only, so
 * a card's own transform (tapped, attacking) and its layout stay untouched and nothing waits for the animation.
 *
 * Performance: an animation the compositor runs keeps its 120 fps whatever the page's own thread is doing (a view
 * arriving mid-swing, the hit's effects being drawn). The compositor only takes animations that replace a property,
 * not ones added on top of another. So a card's three kinds of motion move three nested layers: its flights (flip.ts)
 * the card, its swings the layer inside it, its hits (knockback, shakes, a trigger's wiggle) the picture inside that.
 * Each replaces on its own layer, and adds only when something else moves that same layer (a dying creature swings
 * and is hit on its held flight, which has no layers inside; an attacker's second swing at another blocker).
 *
 * Plain combat is a lunge of one strength. Fancy combat weighs each hit: a bigger hit winds up further, holds on
 * contact for a few frames (hit-stop), bounces back off its target and knocks the target back.
 */

export type Point = { x: number; y: number };
export type StageBox = { left: number; top: number; right: number; bottom: number };

interface Swing {
  duration: number;
  /** share of the way back the attacker pulls before it lunges */
  windup: number;
  /** how much bigger the attacker grows as it winds up */
  lift: number;
  /** how far into its target it presses at contact, px (attackers; blockers meet it partway) */
  press: number;
  /** offset of the contact frame */
  contact: number;
  /** hit-stop: ms the swing holds on contact */
  hold: number;
  /** slight kinetic tilt in degrees during windup and lunge (fancy combat) */
  tilt: number;
}

const PLAIN: Swing = { duration: 480, windup: 0.08, lift: 1, press: 5, contact: 0.54, hold: 0, tilt: 0 };

// punchier anticipation, lift, lunge tilt, hit-stop, and recoil scaled by strike weight.
const FANCY: Record<HitWeight, Swing> = {
  light: { duration: 500, windup: 0.12, lift: 1.04, press: 7, contact: 0.5, hold: 25, tilt: 2 },
  medium: { duration: 560, windup: 0.16, lift: 1.07, press: 11, contact: 0.52, hold: 50, tilt: 3.5 },
  heavy: { duration: 640, windup: 0.22, lift: 1.11, press: 15, contact: 0.54, hold: 75, tilt: 5 },
  huge: { duration: 740, windup: 0.28, lift: 1.16, press: 20, contact: 0.56, hold: 105, tilt: 6.5 },
};

/** share of the gap a blocker covers striking back: the attacker covers it all, so they meet with a clash */
const BLOCK_SHARE = 0.3;

/** px: the wind-up's pull-back is a share of the travel, but never more than this, however far the target */
const MAX_WINDUP = 32;

/** px a target is knocked back, by weight */
const KNOCKBACK: Record<HitWeight, number> = { light: 8, medium: 15, heavy: 24, huge: 34 };

/** The table's shake for the biggest hit of an update (fancy combat): one per update, however many hit. */
export const TABLE_SHAKE: Record<HitWeight, number> = { light: 0, medium: 2, heavy: 6, huge: 10 };

/** Pure timing calculation for a swing of the given weight and delay (matches `swing()`). */
export function swingTiming(weight: HitWeight, fancy: boolean, delay: number): { contact: number; end: number } {
  const plan = fancy ? FANCY[weight] : PLAIN;
  const contactMs = plan.duration * plan.contact;
  const total = plan.duration + plan.hold;
  return { contact: delay + contactMs + plan.hold, end: delay + total };
}

function unit(from: Point, to: Point): Point {
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  const length = Math.hypot(dx, dy) || 1;
  return { x: dx / length, y: dy / length };
}

type Box = { left: number; top: number; right: number; bottom: number };

/**
 * How far a card is from its place on the table because its flight in (flip.ts: from the stack, a hand) is still
 * running, in stage px. Measured live, a card that attacks while it is still landing would swing from where its
 * flight began, the stack or the top of the table, instead of from where it stands.
 */
export function flightOffset(element: Element | null): Point {
  const flying = element?.getAnimations().some((animation) => animation.id === 'flight' && animation.playState === 'running');
  if (!element || !flying) return { x: 0, y: 0 };
  const translate = getComputedStyle(element).translate;
  if (!translate || translate === 'none') return { x: 0, y: 0 };
  const [x = 0, y = 0] = translate.split(/\s+/).map((part) => parseFloat(part) || 0);
  return { x, y };
}

/** An element's box on screen where it rests, whatever flight is still bringing it there. */
function restingBox(element: Element, scale: number): Box {
  const box = element.getBoundingClientRect();
  const offset = flightOffset(element);
  const dx = offset.x * scale;
  const dy = offset.y * scale;
  return { left: box.left - dx, right: box.right - dx, top: box.top - dy, bottom: box.bottom - dy };
}

/**
 * px a box moves along `direction` (a unit vector) before its edge meets `target`'s: a sweep of one box toward the
 * other, axis by axis. Null when the sweep passes the target by.
 */
export function gapBetween(box: Box, target: Box, direction: Point): number | null {
  const entry = (from: [number, number], to: [number, number], d: number): [number, number] | null => {
    // [when it starts overlapping on this axis, when it stops]
    if (Math.abs(d) < 1e-6) return from[1] <= to[0] || from[0] >= to[1] ? null : [-Infinity, Infinity];
    const a = (to[0] - from[1]) / d;
    const b = (to[1] - from[0]) / d;
    return [Math.min(a, b), Math.max(a, b)];
  };
  const x = entry([box.left, box.right], [target.left, target.right], direction.x);
  const y = entry([box.top, box.bottom], [target.top, target.bottom], direction.y);
  if (!x || !y) return null;
  const start = Math.max(x[0], y[0]);
  if (start > Math.min(x[1], y[1])) return null;
  return Math.max(0, start);
}

/**
 * px (on the stage) a swing travels toward its target: up to the gap between the two edges plus a press into the target (an
 * attacker), or a share of the gap (a blocker striking back). Callers pass half the distance when no gap is known.
 */
export function travel(gap: number, press: number, role: 'attack' | 'block'): number {
  return role === 'block' ? gap * BLOCK_SHARE : gap + press;
}

const MOVES = ['translate', 'scale', 'rotate'];

/**
 * How a motion should combine on this element: replace (run by the compositor) unless another scripted animation
 * already moves it, in which case it adds to that one. CSS animations and transitions use other properties.
 */
export function compositeFor(element: Element, alongside: readonly string[] = []): CompositeOperation {
  const moving = element.getAnimations().some((animation) => {
    if (animation.playState === 'finished' || animation.playState === 'idle') return false;
    // motions that may simply take over from one another (a second hit's shake over the first)
    if (alongside.includes(animation.id)) return false;
    if (typeof CSSAnimation !== 'undefined' && animation instanceof CSSAnimation) return false;
    if (typeof CSSTransition !== 'undefined' && animation instanceof CSSTransition) return false;
    const effect = animation.effect as KeyframeEffect | null;
    return !!effect?.getKeyframes?.().some((frame) => MOVES.some((property) => property in frame));
  });
  return moving ? 'add' : 'replace';
}

/** A 2D linear map (no translation): screen = [a c; b d] · local, as in a CSS matrix(a, b, c, d, e, f). */
export interface Linear {
  a: number;
  b: number;
  c: number;
  d: number;
}

/** A screen-space vector in the local space a linear map draws: the map undone. Unchanged when it can't be undone. */
export function undo(map: Linear, x: number, y: number): Point {
  const det = map.a * map.d - map.b * map.c;
  if (Math.abs(det) < 1e-9) return { x, y };
  return { x: (map.d * x - map.c * y) / det, y: (-map.b * x + map.a * y) / det };
}

/** How an element's own CSS (rotate, scale, transform) turns and sizes what it holds; translation left out. */
function ownLinear(element: Element): DOMMatrix | null {
  const style = getComputedStyle(element);
  let matrix = new DOMMatrix();
  const rotate = style.rotate;
  if (rotate && rotate !== 'none') {
    // "90deg", or "z 90deg" (a turn about another axis isn't one a card makes)
    const parts = rotate.trim().split(/\s+/);
    const angle = parseFloat(parts[parts.length - 1]);
    if (!Number.isNaN(angle) && (parts.length === 1 || parts[0] === 'z')) matrix = matrix.rotate(angle);
  }
  const scale = style.scale;
  if (scale && scale !== 'none') {
    const [sx, sy = sx] = scale.trim().split(/\s+/).map((part) => parseFloat(part));
    if (!Number.isNaN(sx) && !Number.isNaN(sy)) matrix = matrix.scale(sx, sy);
  }
  if (style.transform && style.transform !== 'none') {
    try {
      matrix = matrix.multiply(new DOMMatrix(style.transform));
    } catch {
      return null;
    }
  }
  matrix.e = 0;
  matrix.f = 0;
  return matrix;
}

/**
 * A move on the stage (stage px), in the space an element's `translate` moves it in. A tapped attacker is its card turned
 * a quarter (PermanentStack), and the swing moves the picture inside it: a lunge left up toward the opponent's seat,
 * given as is, came out right up toward the top of the table.
 */
export function toLocal(element: Element, x: number, y: number, scale: number): Point {
  if (typeof DOMMatrix === 'undefined') return { x, y };
  let map = new DOMMatrix();
  for (let node = element.parentElement; node; node = node.parentElement) {
    const own = ownLinear(node);
    if (!own) return { x, y };
    map = own.multiply(map);
  }
  return undo(map, x * scale, y * scale);
}

/** What a hit moves: a card's picture (its body, so the card's own swing is left alone), or the element itself. */
export function hitBody(element: Element): Element {
  return element.querySelector('[data-hit-body]') ?? element;
}

/** What a swing moves: the card inside the box its flights move, or the element itself (a held flight, a seat). */
function swingBody(element: Element): Element {
  return element.querySelector(':scope > [data-swing-body]') ?? element;
}

/**
 * Swing a card at a point, `delay` ms from now. Returns when the hit lands (ms from now, contact plus hit-stop), so
 * the splash, the number and the target's recoil can start there. An attacker travels until it touches its target; a
 * blocker striking back covers part of the gap, and the two meet with a clash.
 */
export function swing(
  element: Element | null,
  from: Point,
  to: Point,
  options: {
    weight: HitWeight;
    fancy: boolean;
    delay: number;
    scale: number;
    target: Element | null;
    role: 'attack' | 'block';
    fromBox?: StageBox | null;
    toBox?: StageBox | null;
  },
): { contact: number; end: number } {
  const plan = options.fancy ? FANCY[options.weight] : PLAIN;
  const distance = Math.hypot(to.x - from.x, to.y - from.y) || 1;
  const direction = unit(from, to);
  // Prefer explicit stage-space boxes (reliable even for lingering departed cards); otherwise measure live elements.
  let gapStage: number | null = null;
  if (options.fromBox && options.toBox) {
    gapStage = gapBetween(options.fromBox, options.toBox, direction);
  } else if (element && options.target) {
    const gap = gapBetween(restingBox(element, options.scale || 1), restingBox(options.target, options.scale || 1), direction);
    gapStage = gap === null ? null : gap / (options.scale || 1);
  }
  const length = travel(gapStage === null ? distance * 0.5 : gapStage, plan.press, options.role);
  const body = element ? swingBody(element) : null;
  // the lunge on the stage, in the turned (tapped) card's own space
  const { x: dx, y: dy } = body ? toLocal(body, direction.x * length, direction.y * length, options.scale || 1) : { x: direction.x * length, y: direction.y * length };
  const pull = Math.min(plan.windup * 0.55, MAX_WINDUP / Math.max(1, Math.hypot(dx, dy)));
  const total = plan.duration + plan.hold;
  const at = (ms: number) => Math.min(1, ms / total);
  const contactMs = plan.duration * plan.contact;
  const windupAt = at(contactMs * 0.45);
  const contactAt = at(contactMs);
  const holdEnd = at(contactMs + plan.hold);
  const tiltSign = direction.x === 0 ? 1 : direction.x > 0 ? 1 : -1;
  const windupTilt = options.fancy ? -plan.tilt * 0.8 * tiltSign : 0;
  const lungeTilt = options.fancy ? plan.tilt * tiltSign : 0;
  const contactScale = options.fancy ? 1 + (plan.lift - 1) * 0.65 : 1;
  const frames: Keyframe[] = [
    { translate: '0 0', scale: '1', rotate: '0deg', offset: 0 },
    { translate: `${-dx * pull}px ${-dy * pull}px`, scale: `${plan.lift}`, rotate: `${windupTilt}deg`, offset: windupAt, easing: 'cubic-bezier(0.38, 0, 0.58, 1)' },
    { translate: `${dx}px ${dy}px`, scale: `${contactScale}`, rotate: `${lungeTilt}deg`, offset: contactAt, easing: 'cubic-bezier(0.2, 0.9, 0.25, 1)' },
  ];
  if (plan.hold > 0) {
    frames.push({ translate: `${dx}px ${dy}px`, scale: `${contactScale}`, rotate: `${lungeTilt}deg`, offset: holdEnd });
  }
  if (options.fancy) {
    // bounce back off the target, past where it started, and settle
    const back = Math.min(0.055, 11 / Math.max(1, Math.hypot(dx, dy)));
    frames.push({ translate: `${-dx * back}px ${-dy * back}px`, scale: '1', rotate: `${-lungeTilt * 0.25}deg`, offset: Math.min(0.94, holdEnd + (1 - holdEnd) * 0.6), easing: 'ease-in-out' });
  }
  frames.push({ translate: '0 0', scale: '1', rotate: '0deg', offset: 1 });
  // added to whatever else moves the card (a creature that died swings on top of its held flight to the graveyard),
  // otherwise on the compositor
  if (body) {
    body.animate(frames, { id: 'swing', duration: total, delay: options.delay, easing: 'ease-in-out', composite: compositeFor(body) });
  }
  return { contact: options.delay + contactMs + plan.hold, end: options.delay + total };
}

/** Knock a hit card or seat back along the direction of the hit, and let it spring back (fancy combat). */
export function recoil(element: Element | null, from: Point, to: Point, weight: HitWeight, delay: number) {
  if (!element) return;
  const body = hitBody(element);
  const along = unit(from, to);
  // the knockback on the stage, in the hit card's own space (a tapped card is turned)
  const turned = toLocal(body, along.x, along.y, 1);
  const length = Math.hypot(turned.x, turned.y) || 1;
  const direction = { x: turned.x / length, y: turned.y / length };
  const distance = KNOCKBACK[weight];
  const tiltMag = weight === 'huge' ? 4.8 : weight === 'heavy' ? 3 : weight === 'medium' ? 1.6 : 0;
  const tilt = tiltMag * (direction.x >= 0 ? 1 : -1);
  const squash = weight === 'heavy' || weight === 'huge' ? '0.94' : '0.97';
  body.animate(
    [
      { translate: '0 0', rotate: '0deg', scale: '1' },
      { translate: `${direction.x * distance}px ${direction.y * distance}px`, rotate: `${tilt}deg`, scale: squash, offset: 0.16, easing: 'cubic-bezier(0.18, 0.85, 0.28, 1)' },
      { translate: `${-direction.x * distance * 0.22}px ${-direction.y * distance * 0.22}px`, rotate: `${-tilt * 0.35}deg`, scale: '1.02', offset: 0.6 },
      { translate: '0 0', rotate: '0deg', scale: '1' },
    ],
    // a creature killed by the hit recoils on top of its held flight (which has no body): added to it
    // a second hit's knockback takes over from the first's
    { id: 'hit', duration: 380 + distance * 6, delay, easing: 'ease-out', composite: compositeFor(body, ['hit']) },
  );
}

/**
 * Shake an element without disturbing its own transform (tapped, attacking), `delay` ms from now: a card's or seat's
 * picture (hitBody), or with `whole` the element itself. The table shakes whole: its first card's picture is not the
 * table, and a land or artifact shaking at every big hit read as hit for no reason.
 */
export function shake(element: Element | null, strength = 8, delay = 0, whole = false) {
  if (!element) return;
  const body = whole ? element : hitBody(element);
  body.animate(
    [0, -1, 1, -0.8, 0.6, -0.3, 0].map((factor) => ({ translate: `${factor * strength}px ${factor * strength * -0.3}px` })),
    { id: 'hit', duration: 420, easing: 'ease-out', delay, composite: compositeFor(body, ['hit']) },
  );
}

/** A heavy landing: the card drops in from above its place and the table thumps (big creatures entering). */
export function thump(element: Element | null, delay: number) {
  if (!element) return;
  element.animate(
    [
      { scale: '1.18', translate: '0 -18px' },
      { scale: '0.97', translate: '0 2px', offset: 0.55, easing: 'cubic-bezier(0.6, 0, 0.9, 0.5)' },
      { scale: '1', translate: '0 0' },
    ],
    { id: 'thump', duration: 420, delay, easing: 'ease-out', composite: compositeFor(element) },
  );
}
