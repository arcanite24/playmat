import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  type RefObject,
} from 'react';
import { useStill } from '../../career/motion';
import { useSettings, type PlaySettings } from '../../stores/settings';

/**
 * Shared table lighting for cards on a match stage or folio page. Cards bias their specular light angle from
 * this ambient lamp plus their tapped orientation, so tapping a foil card physically shifts the sheen across it.
 */
export interface TableLight {
  /** Normalized light position (-1..1) on X and Y across the table (used when liveVars is false). */
  x: number;
  y: number;
  /** Render tier cap for treatments in this zone ('off' | 'subtle' | 'full'). */
  quality: 'off' | 'subtle' | 'full';
  /** When true, CardTreatmentOverlay reads zero-rerender --table-lx / --table-ly CSS vars from an ancestor scope. */
  liveVars?: boolean;
}

export type CardStyleFxMode = PlaySettings['cardStyleFx'];

const DEFAULT_LIGHT: TableLight = { x: -0.35, y: -0.45, quality: 'full', liveVars: false };

export const TableLightContext = createContext<TableLight>(DEFAULT_LIGHT);

export function useTableLight(): TableLight {
  return useContext(TableLightContext);
}

/** Effective card treatment motion mode combining user preference, Card Motion toggle, and OS reduced motion. */
export function useCardStyleFxMode(): CardStyleFxMode {
  const still = useStill();
  const mode = useSettings((state) => (
    state.settings.paintedArt && state.settings.cardStyles !== 'off' && state.settings.animations
      ? state.settings.cardStyleFx
      : 'still'
  ));
  return still ? 'still' : mode;
}

/**
 * Drives living overhead table light CSS custom properties (--table-lx, --table-ly) directly on `hostRef`
 * with a single spring-damped rAF loop (zero React re-renders per frame).
 * Blends calm sinusoidal ambient breathing with smooth pointer tracking across the container.
 */
export function useLivingTableLight(
  hostRef: RefObject<HTMLElement | null>,
  mode: CardStyleFxMode,
  options?: { trackWindow?: boolean },
): TableLight {
  const trackWindow = options?.trackWindow ?? false;

  useEffect(() => {
    const el = hostRef.current;
    if (!el) return;

    if (mode !== 'fancy') {
      el.style.setProperty('--table-lx', '-0.32');
      el.style.setProperty('--table-ly', '-0.44');
      return;
    }

    let raf = 0;
    const pointer = { x: 0, y: 0, active: false };
    const current = { x: -0.32, y: -0.44 };
    const started = performance.now();

    const onMove = (event: PointerEvent) => {
      if (event.pointerType === 'touch') return;
      const box = trackWindow
        ? { left: 0, top: 0, width: window.innerWidth || 1, height: window.innerHeight || 1 }
        : el.getBoundingClientRect();
      if (box.width <= 0 || box.height <= 0) return;
      const nx = Math.max(-1, Math.min(1, ((event.clientX - box.left) / box.width) * 2 - 1));
      const ny = Math.max(-1, Math.min(1, ((event.clientY - box.top) / box.height) * 2 - 1));
      pointer.x = nx;
      pointer.y = ny;
      pointer.active = true;
    };

    const onLeave = () => {
      pointer.active = false;
    };

    const target: EventTarget = trackWindow ? window : el;
    target.addEventListener('pointermove', onMove as EventListener, { passive: true });
    if (!trackWindow) el.addEventListener('pointerleave', onLeave, { passive: true });

    const tick = (now: number) => {
      const t = (now - started) / 1000;
      // Gentle overhead lamp drift (~9s cycle) so even idle foil cards catch the light organically
      const breathX = Math.sin(t * 0.68) * 0.34 - 0.14;
      const breathY = Math.cos(t * 0.49) * 0.24 - 0.30;
      const goalX = pointer.active ? breathX * 0.38 + pointer.x * 0.62 : breathX;
      const goalY = pointer.active ? breathY * 0.38 + pointer.y * 0.56 : breathY;

      current.x += (goalX - current.x) * 0.08;
      current.y += (goalY - current.y) * 0.08;

      el.style.setProperty('--table-lx', current.x.toFixed(4));
      el.style.setProperty('--table-ly', current.y.toFixed(4));
      raf = requestAnimationFrame(tick);
    };

    raf = requestAnimationFrame(tick);

    return () => {
      cancelAnimationFrame(raf);
      target.removeEventListener('pointermove', onMove as EventListener);
      if (!trackWindow) el.removeEventListener('pointerleave', onLeave);
    };
  }, [hostRef, mode, trackWindow]);

  return useMemo<TableLight>(() => ({
    x: -0.32,
    y: -0.44,
    quality: mode === 'subtle' ? 'subtle' : 'full',
    liveVars: mode === 'fancy',
  }), [mode]);
}
