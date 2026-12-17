import { useEffect, useRef, type CSSProperties } from 'react';
import { useStill } from '../../career/motion';
import { useTableLight } from './TableLightContext';
import type { CardFinish, ResolvedLayerUrls } from './types';
import styles from './CardTreatmentOverlay.module.css';

const SPARKLE_FINISHES = new Set<CardFinish>([
  'etched',
  'galaxy',
  'gilded',
  'shattered',
  'starlight',
  'fingerprint',
  'confetti',
  'goldleaf',
  'prismatic',
  'halftone',
  'prismmosaic',
]);

export interface CardTreatmentOverlayProps {
  finish: CardFinish;
  layers?: Pick<ResolvedLayerUrls, 'foilMask' | 'fx'>;
  /** Whether the permanent is tapped on the battlefield (shifts light angle across the card face). */
  tapped?: boolean;
  /** Optional local pointer offset (-1..1) when hovered in hand, binder, or zoom. */
  pointer?: { x: number; y: number } | null;
  /** Plays a one-shot light sweep on mount (e.g. entering the battlefield or capsule reveal). */
  entering?: boolean;
  /** When true, inherits --mx/--my from a parent 3D tilt stage (ItemShowcase / Hero Bench / InteractiveCardStage). */
  inheritLight?: boolean;
}

/**
 * Tier-1 GPU-composited card finish overlay for CardFace (battlefield, hand, stack, binder, zoom).
 * Non-foil matte cards render clean satin paper glare with zero prismatic foil and zero rAF subscriptions.
 */
export function CardTreatmentOverlay({
  finish,
  layers,
  tapped = false,
  pointer = null,
  entering = false,
  inheritLight = false,
}: CardTreatmentOverlayProps) {
  const still = useStill();
  const light = useTableLight();
  const surfaceRef = useRef<HTMLSpanElement>(null);

  const subscribe = light.subscribe;
  const useLiveVars = !inheritLight && !pointer && Boolean(light.liveVars);
  const shouldSubscribe = light.quality !== 'off' && useLiveVars && finish !== 'matte' && !still && Boolean(subscribe);

  useEffect(() => {
    if (!shouldSubscribe || !subscribe) return;
    const el = surfaceRef.current;
    if (!el) return;
    return subscribe((tx, ty) => {
      // Tapping rotates the card 90deg under the overhead lamp, shifting how the specular band crosses the art.
      const lx = tapped ? ty : tx;
      const ly = tapped ? -tx : ty;
      el.style.setProperty('--table-lx', lx.toFixed(4));
      el.style.setProperty('--table-ly', ly.toFixed(4));
    });
  }, [shouldSubscribe, subscribe, tapped]);

  if (light.quality === 'off') return null;

  const lx = pointer ? pointer.x : tapped ? light.y : light.x;
  const ly = pointer ? pointer.y : tapped ? -light.x : light.y;

  const maskUrl = layers?.foilMask;
  const rootStyle = (inheritLight
    ? {
        '--lx': 'var(--mx, -0.32)',
        '--ly': 'var(--my, -0.44)',
        ...(maskUrl ? { '--foil-mask': `url("${maskUrl}")` } : {}),
      }
    : useLiveVars
      ? {
          '--lx': tapped ? 'var(--card-lx, var(--table-lx, -0.44))' : 'var(--card-lx, var(--table-lx, -0.32))',
          '--ly': tapped ? 'var(--card-ly, var(--table-ly, 0.32))' : 'var(--card-ly, var(--table-ly, -0.44))',
          ...(maskUrl ? { '--foil-mask': `url("${maskUrl}")` } : {}),
        }
      : {
          '--lx': lx.toFixed(3),
          '--ly': ly.toFixed(3),
          ...(maskUrl ? { '--foil-mask': `url("${maskUrl}")` } : {}),
        }) as CSSProperties;

  return (
    <span
      ref={surfaceRef}
      className={[
        styles.surface,
        maskUrl ? styles.masked : '',
        useLiveVars && finish !== 'matte' ? styles.live : '',
        light.quality === 'subtle' ? styles.subtle : '',
        still ? styles.still : '',
        entering && !still ? styles.entering : '',
      ].join(' ')}
      data-finish={finish}
      data-tapped={tapped || undefined}
      style={rootStyle}
      aria-hidden="true"
    >
      {finish !== 'matte' && <span className={styles.sheen} />}
      {SPARKLE_FINISHES.has(finish) && <span className={styles.sparkle} />}
      {finish === 'neon' && <span className={styles.emissive} />}
      <span className={styles.glare} />
      {finish !== 'matte' && <span className={styles.rim} />}
    </span>
  );
}

/**
 * Safe 3D Pop-Out foreground layer positioned as a sibling above .card inside .sleeve.
 * Uses pointer-events: none so click, drag, and target hitboxes stay identical to standard cards.
 */
export function PopoutOverhang({ src, bleed = 0.08 }: { src: string; bleed?: number }) {
  const clamped = Math.max(0, Math.min(0.14, bleed));
  return (
    <img
      className={styles.popoutFg}
      src={src}
      alt=""
      draggable={false}
      aria-hidden="true"
      style={{ '--popout-bleed': `${(clamped * 100).toFixed(2)}%` } as CSSProperties}
    />
  );
}
