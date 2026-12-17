import { useEffect, useRef, type CSSProperties, type PointerEvent as ReactPointerEvent, type ReactNode } from 'react';
import { CardShaderStage } from './CardShaderStage';
import { useCardStyleFxMode } from './TableLightContext';
import type { ResolvedCardStyle } from './types';
import styles from './InteractiveCardStage.module.css';

export interface InteractiveCardStageProps {
  /** Resolved card treatment & finish metadata. */
  cardStyle: ResolvedCardStyle;
  /** Card display name (used for alt text). */
  name: string;
  /** 'auto' runs a slow figure-8 light sweep (for non-interactive hover zoom); 'interactive' tracks pointer + gentle idle drift. */
  mode?: 'auto' | 'interactive';
  /** Optional Exploded 3D Layers toggle state. */
  exploded?: boolean;
  /** Optional slim HUD overlay (e.g. for legacy Wave 1-5 frameless full-art styles). */
  overlay?: ReactNode;
  /** Max 3D tilt angle in degrees (defaults to 6 in auto mode, 14 in interactive mode). */
  maxDeg?: number;
  className?: string;
  style?: CSSProperties;
}

/**
 * Tier-2 WebGL2 + multi-plane 3D hero stage shared by CardZoom, CardDetail, CardInspect,
 * PullSequence, and PackReveal. Never mounted in bulk grids (max 1 active WebGL2 hero at a time).
 */
export function InteractiveCardStage({
  cardStyle,
  name,
  mode = 'interactive',
  exploded = false,
  overlay,
  maxDeg,
  className,
  style,
}: InteractiveCardStageProps) {
  const fxMode = useCardStyleFxMode();
  const still = fxMode === 'still';
  const tiltMax = maxDeg ?? (mode === 'auto' ? 5.5 : 14);

  const stageRef = useRef<HTMLDivElement>(null);
  const tiltRef = useRef({ x: -0.22, y: -0.18 });
  const pointerRef = useRef({ x: 0, y: 0, active: false });

  useEffect(() => {
    const el = stageRef.current;
    if (!el) return;

    const applyVars = (x: number, y: number) => {
      el.style.setProperty('--mx', x.toFixed(4));
      el.style.setProperty('--my', y.toFixed(4));
    };

    if (still) {
      tiltRef.current.x = -0.24;
      tiltRef.current.y = -0.22;
      applyVars(-0.24, -0.22);
      return;
    }

    let raf = 0;
    const started = performance.now();
    let lastNow = started;
    const tick = (now: number) => {
      raf = 0;
      if (typeof document !== 'undefined' && document.hidden) return;
      const dt = Math.min(0.05, Math.max(0.001, (now - lastNow) / 1000));
      lastNow = now;
      const t = (now - started) / 1000;
      let goalX: number;
      let goalY: number;

      if (mode === 'interactive' && pointerRef.current.active) {
        goalX = pointerRef.current.x;
        goalY = pointerRef.current.y;
      } else if (mode === 'auto') {
        // Silky figure-8 gallery sweep so hovered cards immediately reveal foil sheen and 3D depth
        goalX = Math.sin(t * 1.12) * 0.56;
        goalY = Math.sin(t * 2.24) * 0.26 - 0.12;
      } else {
        // Gentle idle breathing tilt when pointer is away from the inspect card
        goalX = Math.sin(t * 0.78) * 0.32;
        goalY = Math.cos(t * 0.56) * 0.20 - 0.10;
      }

      const speed = mode === 'interactive' && pointerRef.current.active ? 10.5 : 5.0;
      const alpha = 1 - Math.exp(-speed * dt);
      tiltRef.current.x += (goalX - tiltRef.current.x) * alpha;
      tiltRef.current.y += (goalY - tiltRef.current.y) * alpha;
      applyVars(tiltRef.current.x, tiltRef.current.y);
      raf = requestAnimationFrame(tick);
    };

    const onVisibility = () => {
      if (document.hidden) {
        if (raf) {
          cancelAnimationFrame(raf);
          raf = 0;
        }
      } else if (!raf) {
        lastNow = performance.now();
        raf = requestAnimationFrame(tick);
      }
    };
    if (typeof document !== 'undefined') {
      document.addEventListener('visibilitychange', onVisibility);
    }

    if (typeof document === 'undefined' || !document.hidden) {
      raf = requestAnimationFrame(tick);
    }
    return () => {
      cancelAnimationFrame(raf);
      if (typeof document !== 'undefined') {
        document.removeEventListener('visibilitychange', onVisibility);
      }
    };
  }, [mode, still]);

  const onMove = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (mode !== 'interactive' || still || event.pointerType === 'touch') return;
    const el = stageRef.current;
    if (!el) return;
    const box = el.getBoundingClientRect();
    if (box.width <= 0 || box.height <= 0) return;
    pointerRef.current = {
      x: Math.max(-1, Math.min(1, ((event.clientX - box.left) / box.width) * 2 - 1)),
      y: Math.max(-1, Math.min(1, ((event.clientY - box.top) / box.height) * 2 - 1)),
      active: true,
    };
  };

  const onLeave = () => {
    pointerRef.current.active = false;
  };

  const hasPopout = Boolean(cardStyle.layers.fg || cardStyle.layers.bg || exploded);

  const stageBody = (
    <div className={styles.surface} data-popout={hasPopout || undefined}>
      <CardShaderStage
        key={`${cardStyle.item}-${cardStyle.finish}`}
        art={cardStyle.art}
        alt={name}
        treatment={cardStyle.treatment}
        finish={cardStyle.finish}
        layers={cardStyle.layers}
        tiltRef={tiltRef}
        exploded={exploded}
        still={still}
      />
      {overlay}
    </div>
  );

  return (
    <div
      ref={stageRef}
      className={[styles.host, mode === 'interactive' ? styles.interactive : '', className ?? ''].join(' ')}
      style={{ '--hero-tilt': `${tiltMax}deg`, ...style } as CSSProperties}
      data-exploded={exploded || undefined}
      onPointerMove={mode === 'interactive' ? onMove : undefined}
      onPointerLeave={mode === 'interactive' ? onLeave : undefined}
    >
      <div className={styles.tilt}>
        {stageBody}
      </div>
    </div>
  );
}
