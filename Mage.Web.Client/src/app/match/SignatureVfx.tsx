import { useEffect, useId, useRef, type CSSProperties } from 'react';
import { angleDeg, curvePath, curveSample, lightningPath, seeded, starPolygon, type Point, type SignatureEffect } from './signatureShapes';
import styles from './SignatureVfx.module.css';

/**
 * The signature effects' primitives (cardVfx.ts picks one per spell): authored SVG silhouettes and crisp geometric
 * particles with CSS animations (transform, opacity, and localized SVG stroke-dashoffset only). Positions are stage
 * pixels (signatureShapes.ts has shapes and timings; beats.ts holds impact synchronization).
 */

const pathOf = (points: Point[]) => points.map((point, index) => `${index === 0 ? 'M' : 'L'}${point.x.toFixed(1)} ${point.y.toFixed(1)}`).join(' ');

const at = (point: Point): CSSProperties => ({ left: point.x, top: point.y });

const vars = (values: Record<string, string | number>) => values as CSSProperties;

const ring = (count: number, distance: number, wobble = 0.35) => Array.from({ length: count }, (_, i) => {
  const angle = (i / count) * Math.PI * 2 + (i % 2) * wobble;
  const reach = distance * (0.7 + ((i * 37) % 10) / 30);
  return { dx: Math.round(Math.cos(angle) * reach), dy: Math.round(Math.sin(angle) * reach), angle, deg: Math.round((angle * 180) / Math.PI) };
});

const SHARDS = ring(10, 120, 0.5);
const EMBERS = ring(16, 122, 0.34);
const NEEDLES = ring(10, 118, 0.28);
const MOTES = ring(10, 74, 0.2);
const LEAVES = ring(12, 92, 0.48);
const VOID_SHARDS = ring(14, 114, 0.36);
const SWEEP_SPARKS = ring(18, 420, 0.25);
const DROPLETS = ring(10, 88, 0.35);
const RITUAL_SPARKS = ring(12, 116, 0.22);
const CLAW_SPARKS = ring(10, 102, 0.3);

const LIGHTNING_STAR = starPolygon(66, 20, 8);
const CROSS_STAR = starPolygon(78, 13, 4, 0);
const SWEEP_STAR = starPolygon(190, 62, 8);
const SUMMON_STAR = starPolygon(118, 46, 8);
const RITUAL_STAR = starPolygon(82, 38, 6);
const INSIGHT_STAR = starPolygon(68, 28, 8);

const FIRE_ARC_PATH = 'M-64 -28 Q-12 -88 58 -36 Q-4 -68 -64 -28 Z';
const VOID_WISP_BODY = 'M112 -8 Q74 -98 16 -6 Q62 -64 112 -8 Z';
const VOID_WISP_EDGE = 'M112 -8 Q74 -98 16 -6';
const sanitizeId = (value: string) => value.replace(/[^a-zA-Z0-9_-]/g, '');

function Lightning({ effect }: { effect: SignatureEffect }) {
  const targets = effect.targets.length > 0 ? effect.targets : effect.caster ? [effect.caster] : [effect.from];
  return (
    <>
      <svg className={styles.svg} width={effect.width} height={effect.height} viewBox={`0 0 ${effect.width} ${effect.height}`}>
        {targets.map((target, index) => {
          const main = lightningPath(effect.from, target, effect.key * 7 + index, effect.big ? 11 : 8, effect.big ? 46 : 32);
          const twin = lightningPath(effect.from, target, effect.key * 19 + index + 3, effect.big ? 9 : 7, effect.big ? 28 : 20);
          const splitA = main[Math.max(1, Math.floor(main.length / 3))];
          const splitB = main[Math.min(main.length - 2, Math.floor((main.length * 2) / 3))];
          const dx = target.x - effect.from.x;
          const dy = target.y - effect.from.y;
          const branchA = lightningPath(splitA, { x: splitA.x + dx * 0.24 + 48, y: splitA.y + dy * 0.22 - 36 }, effect.key * 13 + index, 4, 20);
          const branchB = lightningPath(splitB, { x: splitB.x + dx * 0.16 - 42, y: splitB.y + dy * 0.16 + 34 }, effect.key * 23 + index, 4, 18);
          return (
            <g key={index} className={styles.boltGroup}>
              <path d={pathOf(main)} pathLength={1} className={styles.boltRim} />
              <path d={pathOf(main)} pathLength={1} className={styles.boltGlow} />
              <path d={pathOf(twin)} pathLength={1} className={styles.boltTwin} />
              <path d={pathOf(main)} pathLength={1} className={styles.boltCore} />
              <path d={pathOf(branchA)} pathLength={1} className={styles.boltBranch} />
              <path d={pathOf(branchB)} pathLength={1} className={styles.boltBranchLate} />
            </g>
          );
        })}
      </svg>
      {targets.map((target, index) => (
        <span key={index} className={[styles.lightningImpact, effect.big ? styles.bigger : ''].join(' ')} style={at(target)}>
          <span className={styles.lightningFlash} />
          <svg viewBox="-90 -90 180 180" className={styles.lightningBurstSvg}>
            <circle r="60" className={styles.lightningRing} />
            <polygon points={LIGHTNING_STAR} className={styles.lightningStar} />
          </svg>
          {NEEDLES.map((needle, ni) => (
            <span
              key={ni}
              className={styles.needle}
              style={vars({ '--dx': `${needle.dx}px`, '--dy': `${needle.dy}px`, '--deg': `${needle.deg}deg`, '--delay': `${55 + (ni % 3) * 18}ms` })}
            />
          ))}
        </span>
      ))}
    </>
  );
}

/** A luminous flame comet with a glowing heat wake and optical detonation. */
function Fireball({ from, to, big, width, height }: { from: Point; to: Point; big: boolean; width: number; height: number }) {
  const uid = sanitizeId(useId());
  const ref = useRef<HTMLDivElement>(null);
  const deg = angleDeg(from, to);
  const wakePath = `M${from.x.toFixed(1)} ${from.y.toFixed(1)} L${to.x.toFixed(1)} ${to.y.toFixed(1)}`;
  const gx2 = Math.abs(to.x - from.x) < 1 && Math.abs(to.y - from.y) < 1 ? from.x + 1 : to.x;
  const trailId = `fire-trail-${uid}`;
  const plumeId = `fire-plume-${uid}`;
  const tongueId = `fire-tongue-${uid}`;
  const coreId = `fire-core-${uid}`;
  const nucleusId = `fire-nucleus-${uid}`;
  const coronaId = `fire-corona-${uid}`;
  const flareHId = `fire-flare-h-${uid}`;
  const flareVId = `fire-flare-v-${uid}`;

  useEffect(() => {
    ref.current?.animate?.(
      [
        { translate: '0 0', scale: '0.6', opacity: 0.92, offset: 0 },
        { translate: `${to.x - from.x}px ${to.y - from.y}px`, scale: big ? '1.35' : '1.08', opacity: 1, offset: 0.93 },
        { translate: `${to.x - from.x}px ${to.y - from.y}px`, scale: big ? '1.15' : '0.92', opacity: 0, offset: 1 },
      ],
      { duration: 445, easing: 'cubic-bezier(0.5, 0, 0.85, 0.45)', fill: 'forwards' },
    );
  }, [from.x, from.y, to.x, to.y, big]);

  return (
    <>
      <svg className={styles.svg} width={width} height={height} viewBox={`0 0 ${width} ${height}`}>
        <defs>
          <linearGradient id={trailId} gradientUnits="userSpaceOnUse" x1={from.x} y1={from.y} x2={gx2} y2={to.y}>
            <stop offset="0%" className={styles.stopFx} stopOpacity="0" />
            <stop offset="35%" className={styles.stopFx} stopOpacity="0.42" />
            <stop offset="82%" className={styles.stopHot} stopOpacity="0.88" />
            <stop offset="100%" className={styles.stopWhite} stopOpacity="1" />
          </linearGradient>
        </defs>
        <path d={wakePath} pathLength={1} stroke={`url(#${trailId})`} className={styles.fireWakeGlow} />
        <path d={wakePath} pathLength={1} stroke={`url(#${trailId})`} className={styles.fireWakeCore} />
      </svg>
      <div ref={ref} className={styles.cometWrap} style={vars({ ...at(from), rotate: `${deg}deg` })}>
        <span className={styles.cometHalo} />
        <svg viewBox="-150 -44 196 88" className={styles.cometSvg}>
          <defs>
            <linearGradient id={plumeId} x1="0%" y1="50%" x2="100%" y2="50%">
              <stop offset="0%" className={styles.stopDeep} stopOpacity="0" />
              <stop offset="28%" className={styles.stopDeep} stopOpacity="0.38" />
              <stop offset="66%" className={styles.stopFx} stopOpacity="0.88" />
              <stop offset="93%" className={styles.stopHot} stopOpacity="0.98" />
              <stop offset="100%" className={styles.stopWhite} stopOpacity="1" />
            </linearGradient>
            <linearGradient id={tongueId} x1="0%" y1="50%" x2="100%" y2="50%">
              <stop offset="0%" className={styles.stopFx} stopOpacity="0" />
              <stop offset="48%" className={styles.stopFx} stopOpacity="0.58" />
              <stop offset="88%" className={styles.stopHot} stopOpacity="0.88" />
              <stop offset="100%" className={styles.stopHot} stopOpacity="0" />
            </linearGradient>
            <linearGradient id={coreId} x1="0%" y1="50%" x2="100%" y2="50%">
              <stop offset="0%" className={styles.stopFx} stopOpacity="0" />
              <stop offset="38%" className={styles.stopFx} stopOpacity="0.72" />
              <stop offset="78%" className={styles.stopHot} stopOpacity="0.96" />
              <stop offset="100%" className={styles.stopWhite} stopOpacity="1" />
            </linearGradient>
            <radialGradient id={nucleusId} cx="50%" cy="50%" r="50%">
              <stop offset="0%" className={styles.stopWhite} stopOpacity="1" />
              <stop offset="38%" className={styles.stopHot} stopOpacity="0.92" />
              <stop offset="72%" className={styles.stopFx} stopOpacity="0.48" />
              <stop offset="100%" className={styles.stopFx} stopOpacity="0" />
            </radialGradient>
          </defs>
          <path d="M-142 0 C-102 -8 -66 -26 -22 -24 C8 -22 28 -11 28 0 C28 11 8 22 -22 24 C-66 26 -102 8 -142 0 Z" fill={`url(#${plumeId})`} className={styles.cometPlume} />
          <path d="M-126 -8 C-86 -28 -36 -30 4 -12 C-24 -18 -72 -16 -126 -8 Z" fill={`url(#${tongueId})`} className={styles.cometTongue} />
          <path d="M-118 10 C-82 28 -34 28 6 11 C-22 17 -68 15 -118 10 Z" fill={`url(#${tongueId})`} className={styles.cometTongue} />
          <path d="M-74 0 C-46 -9 -18 -13 6 -10 C18 -8 24 -4 24 0 C24 4 18 8 6 10 C-18 13 -46 9 -74 0 Z" fill={`url(#${coreId})`} className={styles.cometPlasma} />
          <circle cx="10" cy="0" r="18" fill={`url(#${nucleusId})`} className={styles.cometNucleus} />
        </svg>
        {[0, 1, 2, 3, 4, 5, 6, 7].map((i) => (
          <span
            key={i}
            className={styles.cometTailSpark}
            style={vars({
              '--tx': `${-26 - i * 16}px`,
              '--ty': `${((i % 2) * 2 - 1) * (4 + (i % 4) * 5)}px`,
              '--spark-w': `${12 + (i % 3) * 4}px`,
              '--delay': `${i * 30}ms`,
            })}
          />
        ))}
      </div>
      <span className={[styles.explosion, big ? styles.bigger : ''].join(' ')} style={at(to)}>
        <span className={styles.fireScorch} />
        <span className={styles.fireFlash} />
        <svg viewBox="-120 -120 240 240" className={styles.fireCoronaSvg}>
          <defs>
            <linearGradient id={coronaId} x1="0%" y1="50%" x2="100%" y2="50%">
              <stop offset="0%" className={styles.stopFx} stopOpacity="0" />
              <stop offset="35%" className={styles.stopHot} stopOpacity="0.92" />
              <stop offset="68%" className={styles.stopFx} stopOpacity="0.82" />
              <stop offset="100%" className={styles.stopFx} stopOpacity="0" />
            </linearGradient>
            <linearGradient id={flareHId} x1="0%" y1="50%" x2="100%" y2="50%">
              <stop offset="0%" className={styles.stopFx} stopOpacity="0" />
              <stop offset="32%" className={styles.stopHot} stopOpacity="0.88" />
              <stop offset="50%" className={styles.stopWhite} stopOpacity="1" />
              <stop offset="68%" className={styles.stopHot} stopOpacity="0.88" />
              <stop offset="100%" className={styles.stopFx} stopOpacity="0" />
            </linearGradient>
            <linearGradient id={flareVId} x1="50%" y1="0%" x2="50%" y2="100%">
              <stop offset="0%" className={styles.stopFx} stopOpacity="0" />
              <stop offset="32%" className={styles.stopHot} stopOpacity="0.88" />
              <stop offset="50%" className={styles.stopWhite} stopOpacity="1" />
              <stop offset="68%" className={styles.stopHot} stopOpacity="0.88" />
              <stop offset="100%" className={styles.stopFx} stopOpacity="0" />
            </linearGradient>
          </defs>
          <circle r="76" className={styles.fireWaveHalo} />
          <circle r="76" className={styles.fireWaveRing} />
          <g className={styles.fireArcs}>
            {[0, 90, 180, 270].map((rot) => (
              <path key={rot} d={FIRE_ARC_PATH} transform={`rotate(${rot})`} fill={`url(#${coronaId})`} />
            ))}
          </g>
          <g className={styles.fireGlint}>
            <path d="M-88 0 Q0 -4.5 88 0 Q0 4.5 -88 0 Z" fill={`url(#${flareHId})`} />
            <path d="M0 -72 Q4.5 0 0 72 Q-4.5 0 0 -72 Z" fill={`url(#${flareVId})`} />
          </g>
        </svg>
        {EMBERS.map((ember, index) => (
          <span
            key={index}
            className={styles.ember}
            style={vars({
              '--dx': `${ember.dx}px`,
              '--dy': `${ember.dy}px`,
              '--deg': `${ember.deg}deg`,
              '--delay': `${410 + (index % 4) * 18}ms`,
              '--scale': `${(0.75 + (index % 3) * 0.25).toFixed(2)}`,
            })}
          />
        ))}
      </span>
    </>
  );
}

/** An obsidian rift and death-sigil collapse for black removal spells. */
function Tendrils({ effect }: { effect: SignatureEffect }) {
  const uid = sanitizeId(useId());
  const big = effect.big ? styles.bigger : '';
  const where = effect.targets.length > 0 ? effect.targets : effect.caster ? [effect.caster] : [effect.from];
  return (
    <>
      {where.map((point, index) => {
        const wispId = `void-wisp-${uid}-${index}`;
        const edgeId = `void-edge-${uid}-${index}`;
        const glintHId = `void-glint-h-${uid}-${index}`;
        const glintVId = `void-glint-v-${uid}-${index}`;
        return (
          <span key={index} className={[styles.tendrils, big].join(' ')} style={at(point)}>
            <span className={styles.voidWell} />
            <svg viewBox="-130 -130 260 260" className={styles.riftWispSvg}>
              <defs>
                <linearGradient id={wispId} x1="0%" y1="0%" x2="100%" y2="100%">
                  <stop offset="0%" className={styles.stopAbyss} stopOpacity="0.96" />
                  <stop offset="52%" className={styles.stopDeep} stopOpacity="0.92" />
                  <stop offset="86%" className={styles.stopFx} stopOpacity="0.62" />
                  <stop offset="100%" className={styles.stopFx} stopOpacity="0" />
                </linearGradient>
                <linearGradient id={edgeId} x1="0%" y1="0%" x2="100%" y2="100%">
                  <stop offset="0%" className={styles.stopFx} stopOpacity="0" />
                  <stop offset="35%" className={styles.stopFx} stopOpacity="0.88" />
                  <stop offset="72%" className={styles.stopHot} stopOpacity="0.95" />
                  <stop offset="100%" className={styles.stopHot} stopOpacity="0" />
                </linearGradient>
              </defs>
              <g className={styles.riftSpiral}>
                {[0, 90, 180, 270].map((rot, wi) => (
                  <g key={rot} transform={`rotate(${rot})`}>
                    <path d={VOID_WISP_BODY} fill={`url(#${wispId})`} className={styles.riftWispBody} />
                    <path
                      d={VOID_WISP_EDGE}
                      pathLength={1}
                      stroke={`url(#${edgeId})`}
                      className={styles.riftWispEdge}
                      style={vars({ '--delay': `${wi * 35}ms` })}
                    />
                  </g>
                ))}
              </g>
            </svg>
            <svg viewBox="-115 -115 230 230" className={styles.deathSigilSvg}>
              <circle r="86" className={styles.deathSigilOuter} />
              <circle r="64" className={styles.deathSigilInner} />
              <polygon points="0,-92 5,-86 0,-80 -5,-86" className={styles.deathSigilNotch} />
              <polygon points="92,0 86,5 80,0 86,-5" className={styles.deathSigilNotch} />
              <polygon points="0,92 -5,86 0,80 5,86" className={styles.deathSigilNotch} />
              <polygon points="-92,0 -86,-5 -80,0 -86,5" className={styles.deathSigilNotch} />
            </svg>
            <span className={styles.voidFlash} />
            <span className={styles.voidWave} />
            <svg viewBox="-100 -100 200 200" className={styles.voidGlintSvg}>
              <defs>
                <linearGradient id={glintHId} x1="0%" y1="50%" x2="100%" y2="50%">
                  <stop offset="0%" className={styles.stopFx} stopOpacity="0" />
                  <stop offset="32%" className={styles.stopHot} stopOpacity="0.9" />
                  <stop offset="50%" className={styles.stopWhite} stopOpacity="1" />
                  <stop offset="68%" className={styles.stopHot} stopOpacity="0.9" />
                  <stop offset="100%" className={styles.stopFx} stopOpacity="0" />
                </linearGradient>
                <linearGradient id={glintVId} x1="50%" y1="0%" x2="50%" y2="100%">
                  <stop offset="0%" className={styles.stopFx} stopOpacity="0" />
                  <stop offset="32%" className={styles.stopHot} stopOpacity="0.9" />
                  <stop offset="50%" className={styles.stopWhite} stopOpacity="1" />
                  <stop offset="68%" className={styles.stopHot} stopOpacity="0.9" />
                  <stop offset="100%" className={styles.stopFx} stopOpacity="0" />
                </linearGradient>
              </defs>
              <path d="M-68 0 Q0 -4 68 0 Q0 4 -68 0 Z" fill={`url(#${glintHId})`} />
              <path d="M0 -84 Q5 0 0 84 Q-5 0 0 -84 Z" fill={`url(#${glintVId})`} />
            </svg>
            {VOID_SHARDS.map((shard, si) => (
              <span
                key={si}
                className={si % 3 === 0 ? styles.voidMote : styles.voidShard}
                style={vars({
                  '--dx': `${shard.dx}px`,
                  '--dy': `${shard.dy - (si % 3 === 0 ? 18 : 0)}px`,
                  '--deg': `${shard.deg}deg`,
                  '--delay': `${445 + (si % 4) * 20}ms`,
                })}
              />
            ))}
          </span>
        );
      })}
    </>
  );
}

/** A curved Bezier siphon or psychic tether with motes riding the exact path. */
function CurvedTether({
  from,
  to,
  bend,
  count,
  travel,
  mode,
}: {
  from: Point;
  to: Point;
  bend: number;
  count: number;
  travel: number;
  mode: 'drain' | 'mind';
}) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const children = ref.current?.children;
    if (!children) return;
    Array.from(children).forEach((el, index) => {
      const steps = 6;
      const frames: Keyframe[] = [];
      for (let s = 0; s <= steps; s++) {
        const t = s / steps;
        const p = curveSample(from, to, bend, t);
        const scale = mode === 'mind' ? (t < 0.25 ? 0.5 + t * 2 : 1.05 - t * 0.45) : (0.45 + Math.sin(t * Math.PI) * 0.7);
        frames.push({
          translate: `${(p.x - from.x).toFixed(1)}px ${(p.y - from.y).toFixed(1)}px`,
          scale: `${scale.toFixed(2)}`,
          opacity: t === 0 ? 0 : t === 1 ? 0.25 : 1,
        });
      }
      el.animate?.(frames, {
        duration: travel,
        delay: index * (mode === 'mind' ? 60 : 75),
        easing: 'cubic-bezier(0.35, 0, 0.55, 1)',
        fill: 'both',
      });
    });
  }, [from, to, bend, travel, mode]);

  return (
    <div ref={ref} className={styles.anchor} style={at(from)}>
      {Array.from({ length: count }, (_, i) => (
        <span key={i} className={mode === 'mind' ? styles.thoughtShard : styles.siphonOrb} />
      ))}
    </div>
  );
}

function Effect({ effect }: { effect: SignatureEffect }) {
  const ink = styles[`ink-${effect.ink}`];
  const big = effect.big ? styles.bigger : '';
  const where = effect.targets.length > 0 ? effect.targets : effect.caster ? [effect.caster] : [effect.from];
  switch (effect.fx) {
    case 'lightning':
      return <div className={ink}><Lightning effect={effect} /></div>;
    case 'fire':
      return <div className={ink}>{where.map((to, index) => <Fireball key={index} from={effect.from} to={to} big={effect.big} width={effect.width} height={effect.height} />)}</div>;
    case 'beam':
      return (
        <div className={ink}>
          {where.map((point, index) => (
            <span key={index} className={[styles.beamGroup, big].join(' ')} style={at(point)}>
              <span className={styles.beamShaft} style={{ height: Math.max(260, point.y + 140) }}>
                <span className={styles.beamMid} />
                <span className={styles.beamCore} />
              </span>
              <svg viewBox="-110 -110 220 220" className={styles.sanctuarySvg}>
                <circle r="76" className={styles.sanctuaryOuter} />
                <circle r="54" className={styles.sanctuaryInner} />
                <polygon points="0,-88 7,-76 0,-64 -7,-76" className={styles.sanctuaryGem} />
                <polygon points="88,0 76,7 64,0 76,-7" className={styles.sanctuaryGem} />
                <polygon points="0,88 7,76 0,64 -7,76" className={styles.sanctuaryGem} />
                <polygon points="-88,0 -76,7 -64,0 -76,-7" className={styles.sanctuaryGem} />
              </svg>
              <svg viewBox="-90 -90 180 180" className={styles.crossStarSvg}>
                <polygon points={CROSS_STAR} className={styles.crossStar} />
              </svg>
              <span className={styles.beamWaveA} />
              <span className={styles.beamWaveB} />
              {MOTES.map((mote, mi) => (
                <span key={mi} className={styles.diamondRise} style={vars({ '--dx': `${Math.round(mote.dx * 0.72)}px`, '--delay': `${mi * 55}ms` })} />
              ))}
            </span>
          ))}
        </div>
      );
    case 'counter':
      return (
        <div className={ink}>
          {where.map((point, index) => (
            <span key={index} className={[styles.glyph, big].join(' ')} style={at(point)}>
              <svg viewBox="-60 -60 120 120" className={styles.glyphRing}>
                <circle r="50" className={styles.glyphOuter} />
                <circle r="38" className={styles.glyphInner} />
                <path d="M-26 -26 L26 26 M26 -26 L-26 26" className={styles.glyphCross} />
              </svg>
              {SHARDS.map((shard, si) => <span key={si} className={styles.shard} style={vars({ '--dx': `${shard.dx}px`, '--dy': `${shard.dy}px`, '--turn': `${shard.angle}rad` })} />)}
            </span>
          ))}
        </div>
      );
    case 'sweep': {
      const center = { x: effect.width / 2, y: effect.height / 2 };
      const maxDim = Math.max(effect.width, effect.height);
      return (
        <div className={ink}>
          <span className={styles.sweepVeil} style={{ width: effect.width, height: effect.height }} />
          <span className={[styles.cataclysm, big].join(' ')} style={at(center)}>
            <svg viewBox="-220 -220 440 440" className={styles.cataclysmSvg}>
              <circle r="198" className={styles.cataclysmOuter} />
              <circle r="148" className={styles.cataclysmInner} />
              <polygon points={SWEEP_STAR} className={styles.cataclysmStar} />
            </svg>
            <span className={styles.sweepWaveRingA} style={{ width: maxDim * 0.9, height: maxDim * 0.9 }} />
            <span className={styles.sweepWaveRingB} style={{ width: maxDim * 0.9, height: maxDim * 0.9 }} />
            {SWEEP_SPARKS.map((spark, si) => (
              <span
                key={si}
                className={styles.sweepSpark}
                style={vars({ '--dx': `${spark.dx}px`, '--dy': `${Math.round(spark.dy * 0.65)}px`, '--deg': `${spark.deg}deg`, '--delay': `${(si % 5) * 45}ms` })}
              />
            ))}
          </span>
          <span className={[styles.sweepBar, big].join(' ')} style={vars({ width: effect.width, height: effect.height * 0.36, '--travel': `${effect.height * 1.4}px` })}>
            <span className={styles.sweepEdge} />
          </span>
        </div>
      );
    }
    case 'tendrils':
      return <div className={ink}><Tendrils effect={effect} /></div>;
    case 'growth':
      return (
        <div className={ink}>
          {where.map((point, index) => (
            <span key={index} className={[styles.growth, big].join(' ')} style={at(point)}>
              <span className={styles.growRing} />
              <span className={[styles.growRing, styles.later].join(' ')} />
              <svg viewBox="-100 -100 200 200" className={styles.vineSvg}>
                <path d="M-54 64 C-88 18 -72 -42 -12 -64 C16 -74 36 -54 24 -36" pathLength={1} className={styles.vineRim} />
                <path d="M-54 64 C-88 18 -72 -42 -12 -64 C16 -74 36 -54 24 -36" pathLength={1} className={styles.vineCore} />
                <path d="M54 64 C88 18 72 -42 12 -64 C-16 -74 -36 -54 -24 -36" pathLength={1} className={styles.vineRim} />
                <path d="M54 64 C88 18 72 -42 12 -64 C-16 -74 -36 -54 -24 -36" pathLength={1} className={styles.vineCore} />
              </svg>
              <svg viewBox="-50 -70 100 120" className={styles.chevronSvg}>
                <path d="M-28 28 L0 0 L28 28" className={styles.chevronRim} />
                <path d="M-28 28 L0 0 L28 28" className={styles.chevronCore} />
                <path d="M-22 4 L0 -18 L22 4" className={styles.chevronRim} />
                <path d="M-22 4 L0 -18 L22 4" className={styles.chevronCore} />
                <path d="M-16 -20 L0 -36 L16 -20" className={styles.chevronRim} />
                <path d="M-16 -20 L0 -36 L16 -20" className={styles.chevronCore} />
              </svg>
              {LEAVES.map((leaf, li) => (
                <span key={li} className={styles.leaf} style={vars({ '--dx': `${leaf.dx}px`, '--dy': `${leaf.dy - 46}px`, '--turn': `${leaf.angle * 2}rad` })} />
              ))}
            </span>
          ))}
        </div>
      );
    case 'halo':
      return (
        <div className={ink}>
          {where.map((point, index) => (
            <span key={index} className={[styles.halo, big].join(' ')} style={at(point)}>
              <span className={styles.haloFrame} />
              <svg viewBox="-110 -50 220 100" className={styles.haloCrownSvg}>
                <ellipse cx="0" cy="0" rx="88" ry="26" className={styles.haloFiligree} />
                <ellipse cx="0" cy="0" rx="74" ry="20" className={styles.haloInner} />
                <polygon points="0,-38 6,-26 0,-14 -6,-26" className={styles.haloStar} />
                <polygon points="88,0 96,4 88,8 80,4" className={styles.haloStar} />
                <polygon points="-88,0 -80,4 -88,8 -96,4" className={styles.haloStar} />
                <polygon points="0,34 6,24 0,14 -6,24" className={styles.haloStar} />
              </svg>
              {MOTES.map((mote, mi) => (
                <span key={mi} className={styles.glint} style={vars({ '--dx': `${mote.dx}px`, '--dy': `${Math.round(mote.dy * 0.45 - 82)}px`, '--delay': `${240 + mi * 45}ms` })} />
              ))}
            </span>
          ))}
        </div>
      );
    case 'bounce':
      return (
        <div className={ink}>
          {where.map((point, index) => (
            <span key={index} className={[styles.whirl, big].join(' ')} style={at(point)}>
              <span className={styles.splashBase} />
              <svg viewBox="-110 -120 220 200" className={styles.cycloneSvg}>
                <path d="M-76 34 C-72 -6 72 -6 76 22 C78 44 -48 52 -58 22" pathLength={1} className={styles.cycloneArcA} />
                <path d="M-64 -2 C-58 -40 62 -40 66 -12 C68 8 -40 16 -46 -12" pathLength={1} className={styles.cycloneArcB} />
                <path d="M-46 -38 C-40 -70 46 -70 48 -46 C50 -30 -28 -24 -32 -46" pathLength={1} className={styles.cycloneArcC} />
                <path d="M-24 -68 L0 -96 L24 -68" className={styles.bounceChevron} />
              </svg>
              {DROPLETS.map((drop, di) => (
                <span key={di} className={styles.dropSpin} style={vars({ '--dx': `${drop.dx}px`, '--dy': `${-95 - (di % 4) * 28}px`, '--delay': `${di * 35}ms` })} />
              ))}
            </span>
          ))}
        </div>
      );
    case 'insight': {
      const point = effect.caster ?? effect.from;
      return (
        <div className={ink}>
          <span className={[styles.orbit, big].join(' ')} style={at(point)}>
            <svg viewBox="-115 -115 230 230" className={styles.astrolabeSvg}>
              <circle r="98" className={styles.astroOuter} />
              <circle r="76" className={styles.astroMid} />
              <polygon points={INSIGHT_STAR} className={styles.astroStar} />
              <path d="M-32 0 Q0 -22 32 0 Q0 22 -32 0 Z" className={styles.astroEye} />
              <circle r="7" className={styles.astroPupil} />
            </svg>
            {[0, 1, 2, 3, 4, 5].map((i) => (
              <span key={i} className={styles.runeCard} style={vars({ '--start': `${i * 60}deg`, '--delay': `${i * 40}ms` })} />
            ))}
            {MOTES.slice(0, 8).map((mote, mi) => (
              <span key={mi} className={styles.glint} style={vars({ '--dx': `${Math.round(mote.dx * 1.4)}px`, '--dy': `${Math.round(mote.dy * 1.1 - 12)}px`, '--delay': `${180 + mi * 40}ms` })} />
            ))}
          </span>
        </div>
      );
    }
    case 'mill': {
      const spills = effect.spills.length > 0 ? effect.spills : where.map((point) => ({ at: point, count: effect.big ? 8 : 5 }));
      return (
        <div className={ink}>
          {spills.map((spill, index) => (
            <span key={index} className={[styles.spill, big].join(' ')} style={at(spill.at)}>
              <svg viewBox="-90 -90 180 180" className={styles.riftSvg}>
                <circle r="48" className={styles.riftCore} />
                <path d="M-66 0 A66 66 0 0 1 0 -66" className={styles.riftArcA} />
                <path d="M66 0 A66 66 0 0 1 0 66" className={styles.riftArcA} />
                <path d="M-46 -22 A50 50 0 0 1 42 -28" className={styles.riftArcB} />
                <path d="M46 22 A50 50 0 0 1 -42 28" className={styles.riftArcB} />
              </svg>
              {Array.from({ length: Math.min(12, Math.max(3, spill.count)) }, (_, i) => {
                const random = seeded(effect.key * 31 + index * 7 + i);
                return (
                  <span
                    key={i}
                    className={styles.sheet}
                    style={vars({
                      '--dx': `${Math.round((random() - 0.5) * 280)}px`,
                      '--dy': `${Math.round(36 + random() * 140)}px`,
                      '--turn': `${Math.round((random() - 0.5) * 540)}deg`,
                      '--delay': `${i * 55}ms`,
                    })}
                  />
                );
              })}
            </span>
          ))}
        </div>
      );
    }
    case 'mind': {
      const sink = effect.caster ?? effect.from;
      const sources = where.filter((point) => point !== sink);
      const list = sources.length > 0 ? sources : [effect.from];
      return (
        <div className={ink}>
          <svg className={styles.svg} width={effect.width} height={effect.height} viewBox={`0 0 ${effect.width} ${effect.height}`}>
            {list.map((source, index) => {
              const bend = index % 2 === 0 ? 0.2 : -0.2;
              const d = curvePath(source, sink, bend);
              return (
                <g key={index}>
                  <path d={d} pathLength={1} className={styles.tetherRim} />
                  <path d={d} pathLength={1} className={styles.tetherCore} />
                </g>
              );
            })}
          </svg>
          {list.map((source, index) => (
            <span key={`eye-${index}`} className={[styles.mindNode, big].join(' ')} style={at(source)}>
              <svg viewBox="-85 -85 170 170" className={styles.mindSvg}>
                <path d="M-46 0 Q0 -30 46 0 Q0 30 -46 0 Z" className={styles.mindEye} />
                <polygon points="0,-16 12,0 0,16 -12,0" className={styles.mindPupil} />
                <path d="M-64 -44 L-18 -14 M58 -48 L16 -12 M-52 52 L-14 14 M62 46 L18 14" pathLength={1} className={styles.mindCrack} />
              </svg>
            </span>
          ))}
          {list.map((source, index) => (
            <CurvedTether
              key={`pull-${index}`}
              from={source}
              to={sink}
              bend={index % 2 === 0 ? 0.2 : -0.2}
              count={5}
              travel={640}
              mode="mind"
            />
          ))}
          <span className={styles.mindGather} style={at(sink)} />
        </div>
      );
    }
    case 'drain': {
      const sink = effect.caster ?? effect.from;
      const sources = where.filter((point) => point !== sink);
      const list = sources.length > 0 ? sources : [effect.from];
      return (
        <div className={ink}>
          <svg className={styles.svg} width={effect.width} height={effect.height} viewBox={`0 0 ${effect.width} ${effect.height}`}>
            {list.map((source, index) => {
              const bend = index % 2 === 0 ? -0.22 : 0.22;
              const d = curvePath(source, sink, bend);
              return (
                <g key={index}>
                  <path d={d} pathLength={1} className={styles.siphonRim} />
                  <path d={d} className={styles.siphonFlow} />
                </g>
              );
            })}
          </svg>
          {list.map((source, index) => (
            <span key={`harv-${index}`} className={styles.harvestRing} style={at(source)} />
          ))}
          {list.map((source, index) => (
            <CurvedTether
              key={`orb-${index}`}
              from={source}
              to={sink}
              bend={index % 2 === 0 ? -0.22 : 0.22}
              count={6}
              travel={680}
              mode="drain"
            />
          ))}
          <span className={styles.drainGather} style={at(sink)}>
            <span className={styles.drainBloomRing} />
            {MOTES.slice(0, 6).map((mote, mi) => (
              <span key={mi} className={styles.glint} style={vars({ '--dx': `${Math.round(mote.dx * 0.8)}px`, '--dy': `${-58 - (mi % 3) * 18}px`, '--delay': `${560 + mi * 40}ms` })} />
            ))}
          </span>
        </div>
      );
    }
    case 'ritual': {
      const sink = effect.caster ?? effect.from;
      return (
        <div className={ink}>
          <span className={[styles.ritual, big].join(' ')} style={at(sink)}>
            <svg viewBox="-140 -140 280 280" className={styles.ritualSvg}>
              <circle r="118" className={styles.ritualOuter} />
              <polygon points={RITUAL_STAR} className={styles.ritualStar} />
              {[0, 1, 2, 3, 4, 5, 6, 7].map((i) => {
                const angle = (i / 8) * Math.PI * 2;
                const x = Math.cos(angle) * 130;
                const y = Math.sin(angle) * 130;
                const qx = x * 0.45 - y * 0.32;
                const qy = y * 0.45 + x * 0.32;
                return <path key={i} d={`M${x.toFixed(0)} ${y.toFixed(0)} Q${qx.toFixed(0)} ${qy.toFixed(0)} 0 0`} pathLength={1} className={styles.ritualSpiral} style={vars({ '--delay': `${i * 25}ms` })} />;
              })}
            </svg>
            <span className={styles.ritualSurge} />
            {RITUAL_SPARKS.map((spark, si) => (
              <span key={si} className={styles.ritualSpark} style={vars({ '--dx': `${spark.dx}px`, '--dy': `${spark.dy}px`, '--deg': `${spark.deg}deg` })} />
            ))}
          </span>
        </div>
      );
    }
    case 'summon': {
      const point = effect.targets[0] ?? effect.caster ?? effect.from;
      return (
        <div className={ink}>
          <span className={[styles.summon, big].join(' ')} style={at(point)}>
            <svg viewBox="-140 -140 280 280" className={styles.gateSvg}>
              <circle r="122" className={styles.gateOuter} />
              <circle r="86" className={styles.gatePortal} />
              <polygon points={SUMMON_STAR} className={styles.gateStar} />
            </svg>
            {[0, 1, 2, 3, 4, 5, 6, 7].map((i) => (
              <span key={i} className={styles.taperRay} style={vars({ '--turn': `${i * 45}deg` })} />
            ))}
            {MOTES.map((mote, mi) => (
              <span key={mi} className={styles.diamondRise} style={vars({ '--dx': `${Math.round(mote.dx * 1.15)}px`, '--delay': `${mi * 48}ms` })} />
            ))}
          </span>
        </div>
      );
    }
    case 'claws':
      return (
        <div className={ink}>
          {where.map((point, index) => (
            <span key={index} className={[styles.claws, big].join(' ')} style={at(point)}>
              <svg viewBox="-125 -95 250 190" className={styles.clawSvg}>
                {[-1, 0, 1].map((i) => {
                  const oy = i * 32;
                  const d = `M-108 ${oy + 12} Q-8 ${oy - 32} 108 ${oy - 8} Q0 ${oy - 14} -108 ${oy + 12} Z`;
                  return (
                    <g key={i} className={styles.clawMark} style={vars({ '--delay': `${(i + 1) * 55}ms` })}>
                      <path d={d} className={styles.clawRim} />
                      <path d={d} className={styles.clawCore} />
                    </g>
                  );
                })}
              </svg>
              <span className={styles.clawFlash} />
              {CLAW_SPARKS.map((spark, si) => (
                <span key={si} className={styles.needle} style={vars({ '--dx': `${spark.dx}px`, '--dy': `${spark.dy}px`, '--deg': `${spark.deg}deg`, '--delay': `${110 + (si % 3) * 20}ms` })} />
              ))}
            </span>
          ))}
        </div>
      );
  }
}

/** The signature effects playing now, and the table's shake for the big ones. */
export function SignatureVfx({ effects }: { effects: readonly SignatureEffect[] }) {
  return <>{effects.map((effect) => <Effect key={effect.key} effect={effect} />)}</>;
}
