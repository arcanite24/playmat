import { useRef, type CSSProperties, type PointerEvent as ReactPointerEvent, type ReactNode } from 'react';
import { useCardStyleFxMode } from './TableLightContext';
import styles from './TiltCard.module.css';

export interface TiltCardProps {
  children: ReactNode;
  /** Disable 3D hover tilt (e.g. for matte/locked items when tilt isn't needed). */
  disabled?: boolean;
  /** Maximum tilt angle in degrees on hover (default 9). */
  maxDeg?: number;
  className?: string;
  style?: CSSProperties;
}

/**
 * Zero-rerender GPU 3D hover-tilt wrapper for Tier-1 CardFace cards across Wardrobe, Capsules,
 * Binders, and Deck Builder grids. Updates local CSS vars (--mx, --my, --card-lx, --card-ly)
 * directly on its DOM node so foil masks and Pop-Out overhangs respond smoothly at 60fps.
 */
export function TiltCard({
  children,
  disabled = false,
  maxDeg = 9,
  className,
  style,
}: TiltCardProps) {
  const mode = useCardStyleFxMode();
  const ref = useRef<HTMLDivElement>(null);
  const active = !disabled && mode !== 'still';

  const onMove = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (!active || event.pointerType === 'touch') return;
    const el = ref.current;
    if (!el) return;
    const box = el.getBoundingClientRect();
    if (box.width <= 0 || box.height <= 0) return;
    const nx = Math.max(-1, Math.min(1, ((event.clientX - box.left) / box.width) * 2 - 1));
    const ny = Math.max(-1, Math.min(1, ((event.clientY - box.top) / box.height) * 2 - 1));
    el.style.setProperty('--mx', nx.toFixed(3));
    el.style.setProperty('--my', ny.toFixed(3));
    el.style.setProperty('--card-lx', nx.toFixed(3));
    el.style.setProperty('--card-ly', ny.toFixed(3));
    el.dataset.tilting = '';
  };

  const onLeave = () => {
    const el = ref.current;
    if (!el) return;
    delete el.dataset.tilting;
    el.style.removeProperty('--mx');
    el.style.removeProperty('--my');
    el.style.removeProperty('--card-lx');
    el.style.removeProperty('--card-ly');
  };

  return (
    <div
      ref={ref}
      className={[styles.host, active ? styles.active : '', className ?? ''].join(' ')}
      style={{ '--tilt-max': `${maxDeg}deg`, ...style } as CSSProperties}
      onPointerMove={active ? onMove : undefined}
      onPointerLeave={active ? onLeave : undefined}
    >
      <div className={styles.inner}>{children}</div>
    </div>
  );
}
