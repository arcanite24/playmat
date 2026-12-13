import { type CSSProperties } from 'react';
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
  /** When true, inherits --px/--py/--fx/--fy from a parent 3D tilt stage (ItemShowcase / Hero Bench). */
  inheritLight?: boolean;
}

/**
 * Tier-1 GPU-composited card finish overlay for CardFace (battlefield, hand, stack, binder, zoom).
 * Non-foil matte cards render clean satin paper glare with zero prismatic foil.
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
  if (light.quality === 'off') return null;

  // Tapping rotates the card 90deg under the overhead lamp, shifting how the specular band crosses the art.
  const useLiveVars = !inheritLight && !pointer && Boolean(light.liveVars);
  const lx = pointer ? pointer.x : tapped ? light.y : light.x;
  const ly = pointer ? pointer.y : tapped ? -light.x : light.y;

  const maskUrl = layers?.foilMask;
  const rootStyle = (inheritLight
    ? {
        ...(maskUrl ? { '--foil-mask': `url("${maskUrl}")` } : {}),
      }
    : useLiveVars
      ? {
          '--lx': tapped ? 'var(--card-lx, var(--table-ly, -0.44))' : 'var(--card-lx, var(--table-lx, -0.32))',
          '--ly': tapped
            ? 'var(--card-ly, calc(var(--table-lx, -0.32) * -1))'
            : 'var(--card-ly, var(--table-ly, -0.44))',
          '--px': 'calc(50% + var(--lx) * 42%)',
          '--py': 'calc(50% + var(--ly) * 42%)',
          '--fx': 'calc(50% + var(--lx) * 28%)',
          '--fy': 'calc(50% + var(--ly) * 28%)',
          '--angle': tapped ? 'calc(150deg + var(--lx) * 24deg)' : 'calc(114deg + var(--lx) * 24deg)',
          ...(maskUrl ? { '--foil-mask': `url("${maskUrl}")` } : {}),
        }
      : {
          '--lx': lx.toFixed(3),
          '--ly': ly.toFixed(3),
          '--px': `${(50 + lx * 42).toFixed(1)}%`,
          '--py': `${(50 + ly * 42).toFixed(1)}%`,
          '--fx': `${(50 + lx * 28).toFixed(1)}%`,
          '--fy': `${(50 + ly * 28).toFixed(1)}%`,
          '--angle': `${(114 + lx * 24 + (tapped ? 36 : 0)).toFixed(1)}deg`,
          ...(maskUrl ? { '--foil-mask': `url("${maskUrl}")` } : {}),
        }) as CSSProperties;

  return (
    <span
      className={[
        styles.surface,
        maskUrl ? styles.masked : '',
        useLiveVars ? styles.live : '',
        light.quality === 'subtle' ? styles.subtle : '',
        still ? styles.still : '',
        entering && !still ? styles.entering : '',
      ].join(' ')}
      data-finish={finish}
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
