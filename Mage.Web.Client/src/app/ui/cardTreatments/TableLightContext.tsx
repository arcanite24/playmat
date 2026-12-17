import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useRef,
  type RefObject,
} from 'react';
import { useStill } from '../../career/motion';
import { useSettings, type PlaySettings } from '../../stores/settings';

export type TableLightListener = (x: number, y: number) => void;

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
  /** When true, live CardTreatmentOverlay surfaces subscribe to per-frame table light updates. */
  liveVars?: boolean;
  /**
   * Subscribe a leaf CardTreatmentOverlay surface to living lamp updates.
   * The rAF loop and pointer tracking run only while at least one subscriber is mounted and the tab is visible,
   * avoiding ancestor CSS variable writes and idle per-frame work.
   */
  subscribe?: (listener: TableLightListener) => () => void;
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
 * Drives living overhead table light via a demand-driven pub-sub rAF loop (zero React re-renders and zero
 * ancestor DOM style mutations). Only activates while `mode === 'fancy'`, at least one live foil overlay is
 * subscribed, and the document is visible.
 */
export function useLivingTableLight(
  hostRef: RefObject<HTMLElement | null>,
  mode: CardStyleFxMode,
  options?: { trackWindow?: boolean },
): TableLight {
  const trackWindow = options?.trackWindow ?? false;
  const listenersRef = useRef<Set<TableLightListener>>(new Set());
  const controlsRef = useRef<{ sync: () => void; current: { x: number; y: number } }>({
    sync: () => undefined,
    current: { x: -0.32, y: -0.44 },
  });

  useEffect(() => {
    const el = hostRef.current;
    const controls = controlsRef.current;
    const pointer = { x: 0, y: 0, active: false };
    const current = controls.current;
    current.x = -0.32;
    current.y = -0.44;

    if (mode !== 'fancy') {
      controls.sync = () => undefined;
      for (const listener of listenersRef.current) listener(-0.32, -0.44);
      return;
    }

    let raf = 0;
    let listeningPointer = false;
    let started = performance.now();
    let lastNow = started;

    const onMove = (event: PointerEvent) => {
      if (event.pointerType === 'touch') return;
      const box = trackWindow || !el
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

    const target: EventTarget | null = trackWindow ? window : el;

    const stopLoop = () => {
      if (raf) {
        cancelAnimationFrame(raf);
        raf = 0;
      }
      if (listeningPointer && target) {
        target.removeEventListener('pointermove', onMove as EventListener);
        if (!trackWindow && el) el.removeEventListener('pointerleave', onLeave);
        listeningPointer = false;
      }
    };

    const tick = (now: number) => {
      raf = 0;
      if (listenersRef.current.size === 0 || (typeof document !== 'undefined' && document.hidden)) {
        stopLoop();
        return;
      }
      const dt = Math.min(0.05, Math.max(0.001, (now - lastNow) / 1000));
      lastNow = now;
      const t = (now - started) / 1000;
      // Gentle overhead lamp drift (~9s cycle) so even idle foil cards catch the light organically
      const breathX = Math.sin(t * 0.68) * 0.34 - 0.14;
      const breathY = Math.cos(t * 0.49) * 0.24 - 0.30;
      const goalX = pointer.active ? breathX * 0.38 + pointer.x * 0.62 : breathX;
      const goalY = pointer.active ? breathY * 0.38 + pointer.y * 0.56 : breathY;

      // Refresh-rate independent exponential damping (~0.08 per 60Hz frame)
      const alpha = 1 - Math.exp(-5.0 * dt);
      current.x += (goalX - current.x) * alpha;
      current.y += (goalY - current.y) * alpha;

      for (const listener of listenersRef.current) {
        listener(current.x, current.y);
      }
      raf = requestAnimationFrame(tick);
    };

    const sync = () => {
      const hidden = typeof document !== 'undefined' && document.hidden;
      if (listenersRef.current.size === 0 || hidden) {
        stopLoop();
        return;
      }
      if (!listeningPointer && target) {
        target.addEventListener('pointermove', onMove as EventListener, { passive: true });
        if (!trackWindow && el) el.addEventListener('pointerleave', onLeave, { passive: true });
        listeningPointer = true;
      }
      if (!raf) {
        lastNow = performance.now();
        if (started === 0) started = lastNow;
        raf = requestAnimationFrame(tick);
      }
    };

    controls.sync = sync;

    const onVisibility = () => sync();
    if (typeof document !== 'undefined') {
      document.addEventListener('visibilitychange', onVisibility);
    }

    sync();

    return () => {
      controls.sync = () => undefined;
      if (typeof document !== 'undefined') {
        document.removeEventListener('visibilitychange', onVisibility);
      }
      stopLoop();
    };
  }, [hostRef, mode, trackWindow]);

  return useMemo<TableLight>(() => {
    const subscribe = mode === 'fancy'
      ? (listener: TableLightListener) => {
          listenersRef.current.add(listener);
          listener(controlsRef.current.current.x, controlsRef.current.current.y);
          controlsRef.current.sync();
          return () => {
            listenersRef.current.delete(listener);
            controlsRef.current.sync();
          };
        }
      : undefined;

    return {
      x: -0.32,
      y: -0.44,
      quality: mode === 'subtle' ? 'subtle' : 'full',
      liveVars: mode === 'fancy',
      subscribe,
    };
  }, [mode]);
}
