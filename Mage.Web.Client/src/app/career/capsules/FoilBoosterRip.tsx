import { Layers, RotateCcw, Sparkles, X } from 'lucide-react';
import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent as ReactKeyboardEvent,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
} from 'react';
import { registerMessages, useT } from '../../i18n';
import careerMessages from '../../i18n/en/career';
import { CardShaderStage } from '../../ui/cardTreatments/CardShaderStage';
import { CardTreatmentOverlay } from '../../ui/cardTreatments/CardTreatmentOverlay';
import {
  FINISH_LABELS,
  TREATMENT_LABELS,
  type CardFinish,
  type CardTreatment,
  type ResolvedLayerUrls,
} from '../../ui/cardTreatments/types';
import type { Rarity } from '../../ui/cosmeticsCatalog';
import { playCareerCue } from '../careerSound';
import { useStill } from '../motion';
import styles from './FoilBoosterRip.module.css';

registerMessages(careerMessages);

export interface RipCardItem {
  id: string;
  /** Optional catalog item id used by custom card actions (defaults to id). */
  itemId?: string;
  card: string;
  setLabel: string;
  /** Optional progress text within the set (for example, "3 of 5"). */
  setProgress?: string;
  serial: string;
  rarity: Rarity;
  treatment: CardTreatment;
  finish: CardFinish;
  art: string;
  layers: ResolvedLayerUrls;
  accent?: string;
  /** True when pulling this card completed its set. */
  setDone?: boolean;
  /** True when pulling this card completed the entire machine. */
  machineDone?: boolean;
}

export interface FoilBoosterRipProps {
  /** Pack title (e.g. "Atelier Press"). */
  title?: string;
  /** Subtitle above the title. */
  kicker?: string;
  /** Optional wave label stamped on the sealed foil pouch (e.g. "Wave 6"). */
  waveLabel?: string;
  /** Machine cabinet body tint for the sealed foil pouch. */
  cabinetBody?: string;
  /** Machine cabinet trim / accent color for the sealed foil pouch. */
  cabinetTrim?: string;
  /** Optional full-bleed 2:3 booster pack wrapper artwork URL. */
  packArt?: string;
  /** Layout mode: inline inside a page or modal inside a full-viewport pull dialog. */
  mode?: 'inline' | 'modal';
  /** Cards inside the pack, ordered from first revealed to final chase. */
  cards: readonly RipCardItem[];
  /** Optional custom actions rendered below the revealed card (such as WearButton). */
  renderCardActions?: (card: RipCardItem) => ReactNode;
  /** Optional primary button label on the final card when onFinish is provided. */
  primaryFinalLabel?: string;
  /** Optional close button label (defaults to "Save for later" in modal mode). */
  closeLabel?: string;
  /** Optional close handler when rendered as an overlay/modal. */
  onClose?: () => void;
  /** Optional callback once the final card has been reached. */
  onComplete?: () => void;
  /** Optional finish handler for production pulls, replacing "Rip Again" on the final card. */
  onFinish?: () => void;
}

type RipPhase = 'sealed' | 'emerging' | 'stack';

/**
 * Interactive WebGL2 + tactile physics foil booster ripper and 3D card stack styled in Playmat's dark Atelier aesthetic:
 * - Click anywhere on the pack (or drag across the top tear strip) to rip the Mylar foil open with procedural foley audio.
 * - Move pointer to tilt every card live in WebGL2 3D; click or drag/swipe to flick through multi-card stacks.
 */
export function FoilBoosterRip({
  title = 'Atelier Pack Prototype',
  kicker,
  waveLabel,
  cabinetBody,
  cabinetTrim,
  packArt,
  mode = 'inline',
  cards,
  renderCardActions,
  primaryFinalLabel,
  closeLabel,
  onClose,
  onComplete,
  onFinish,
}: FoilBoosterRipProps) {
  const t = useT();
  const still = useStill();
  const [phase, setPhase] = useState<RipPhase>('sealed');
  const [tear, setTear] = useState(0); // 0..1 drag progress
  const [stripGone, setStripGone] = useState(false);

  const [index, setIndex] = useState(0);
  const [exiting, setExiting] = useState<{
    card: RipCardItem;
    dir: 'left' | 'right';
    startX: number;
    startY: number;
    serial: number;
  } | null>(null);
  const [dragOffset, setDragOffset] = useState({ x: 0, y: 0 });
  const [isDraggingCard, setIsDraggingCard] = useState(false);
  const [exploded, setExploded] = useState(false);

  const stageRef = useRef<HTMLDivElement>(null);
  const pouchRef = useRef<HTMLDivElement>(null);
  const stackFrameRef = useRef<HTMLDivElement>(null);
  const primaryBtnRef = useRef<HTMLButtonElement>(null);
  const tiltRef = useRef({ x: 0.14, y: -0.1 });
  const targetTilt = useRef({ x: 0.14, y: -0.1 });
  const rafRef = useRef(0);

  const tearDrag = useRef<{ startX: number; width: number; lastTick: number; maxDelta: number; progress: number } | null>(null);
  const cardDrag = useRef<{ startX: number; startY: number; dx: number; dy: number; dragging: boolean } | null>(null);
  const rippingRef = useRef(false);
  const completedRef = useRef(false);
  const exitSeq = useRef(0);
  const timers = useRef<number[]>([]);

  const current = cards[index] ?? cards[0];
  const remaining = Math.max(0, cards.length - 1 - index);
  const isFinal = index >= cards.length - 1;
  const hasLayers = Boolean(current?.layers.fg || current?.layers.bg || current?.layers.frame);
  const cardCountLabel = t('capsules.rip.cardCount', { count: cards.length });

  // Preload every card face + FX map while the pack is still sealed so WebGL2 shaders appear smoothly with zero pop-in.
  useEffect(() => {
    const urls = new Set<string>();
    for (const c of cards) {
      if (c.art) urls.add(c.art);
      if (c.layers.fx) urls.add(c.layers.fx);
      if (c.layers.foilMask) urls.add(c.layers.foilMask);
      if (c.layers.fg) urls.add(c.layers.fg);
      if (c.layers.mg) urls.add(c.layers.mg);
      if (c.layers.bg) urls.add(c.layers.bg);
      if (c.layers.vfx) urls.add(c.layers.vfx);
      if (c.layers.frame) urls.add(c.layers.frame);
    }
    urls.forEach((src) => {
      const img = new Image();
      img.src = src;
    });
  }, [cards]);

  const clearTimers = useCallback(() => {
    timers.current.forEach((id) => window.clearTimeout(id));
    timers.current = [];
  }, []);

  useEffect(() => clearTimers, [clearTimers]);

  // Move focus to the primary stack action when entering stack phase in modal mode.
  useEffect(() => {
    if (mode === 'modal' && phase === 'stack') {
      primaryBtnRef.current?.focus();
    }
  }, [mode, phase]);

  // Smooth spring-damped 3D tilt loop updating CSS vars & WebGL2 tiltRef without React re-renders.
  const aimTilt = useCallback((x: number, y: number) => {
    if (still) return;
    targetTilt.current = { x: Math.max(-1, Math.min(1, x)), y: Math.max(-1, Math.min(1, y)) };
    if (rafRef.current) return;
    const step = () => {
      const el = stageRef.current;
      const now = tiltRef.current;
      const goal = targetTilt.current;
      now.x += (goal.x - now.x) * 0.22;
      now.y += (goal.y - now.y) * 0.22;
      if (el) {
        el.style.setProperty('--mx', now.x.toFixed(4));
        el.style.setProperty('--my', now.y.toFixed(4));
        el.style.setProperty('--px', `${(50 + now.x * 46).toFixed(2)}%`);
        el.style.setProperty('--py', `${(50 + now.y * 46).toFixed(2)}%`);
        el.style.setProperty('--fx', `${(50 + now.x * 32).toFixed(2)}%`);
        el.style.setProperty('--fy', `${(50 + now.y * 32).toFixed(2)}%`);
      }
      if (Math.abs(goal.x - now.x) > 0.001 || Math.abs(goal.y - now.y) > 0.001) {
        rafRef.current = requestAnimationFrame(step);
      } else {
        rafRef.current = 0;
      }
    };
    rafRef.current = requestAnimationFrame(step);
  }, [still]);

  useEffect(() => () => cancelAnimationFrame(rafRef.current), []);

  const chimeForCard = useCallback((item: RipCardItem | undefined) => {
    if (!item) return;
    if (
      item.machineDone
      || item.setDone
      || item.rarity === 'mythic'
      || item.finish === 'prismmosaic'
      || item.treatment === 'diorama'
      || item.treatment === 'popout'
    ) {
      playCareerCue('sarChime');
    } else if (item.rarity === 'rare' || item.finish !== 'matte') {
      playCareerCue('holoChime');
    }
  }, []);

  const notifyReachedFinal = useCallback(() => {
    if (completedRef.current) return;
    completedRef.current = true;
    onComplete?.();
  }, [onComplete]);

  const completeRip = useCallback(() => {
    rippingRef.current = true;
    setTear(1);
    setStripGone(true);
    playCareerCue('mylarTear');
    setPhase('emerging');
    const enterStack = () => {
      setPhase('stack');
      chimeForCard(cards[0]);
      if (cards.length <= 1) {
        notifyReachedFinal();
      }
    };
    if (still) {
      enterStack();
      return;
    }
    timers.current.push(
      window.setTimeout(() => {
        playCareerCue('cardFlick');
        enterStack();
      }, 720),
    );
  }, [cards, chimeForCard, notifyReachedFinal, still]);

  const animateAutoRip = useCallback(() => {
    if (phase !== 'sealed' || rippingRef.current) return;
    rippingRef.current = true;
    if (still) {
      completeRip();
      return;
    }
    const start = performance.now();
    let lastTick = 0;
    const step = (now: number) => {
      const p = Math.min(1, (now - start) / 440);
      const eased = 1 - (1 - p) ** 2;
      setTear(eased);
      if (eased - lastTick >= 0.14 && p < 0.95) {
        lastTick = eased;
        playCareerCue('mylarTick');
      }
      if (p < 1) requestAnimationFrame(step);
      else completeRip();
    };
    requestAnimationFrame(step);
  }, [completeRip, phase, still]);

  // ---- Mylar tear strip drag or click gesture ----
  const onTearDown = (event: ReactPointerEvent<HTMLButtonElement>) => {
    if (phase !== 'sealed' || rippingRef.current) return;
    event.preventDefault();
    event.stopPropagation();
    event.currentTarget.setPointerCapture?.(event.pointerId);
    const box = pouchRef.current?.getBoundingClientRect();
    tearDrag.current = {
      startX: event.clientX,
      width: Math.max(140, (box?.width ?? 280) * 0.8),
      lastTick: 0,
      maxDelta: 0,
      progress: 0,
    };
  };

  const onTearMove = (event: ReactPointerEvent<HTMLButtonElement>) => {
    const drag = tearDrag.current;
    if (!drag || phase !== 'sealed' || rippingRef.current) return;
    const dx = Math.abs(event.clientX - drag.startX);
    drag.maxDelta = Math.max(drag.maxDelta, dx);
    const next = Math.max(0, Math.min(1, dx / drag.width));
    drag.progress = next;
    setTear(next);
    if (next - drag.lastTick >= 0.09) {
      drag.lastTick = next;
      playCareerCue('mylarTick');
    }
    if (next >= 0.72) {
      tearDrag.current = null;
      completeRip();
    }
  };

  const onTearUp = () => {
    const drag = tearDrag.current;
    tearDrag.current = null;
    if (!drag || phase !== 'sealed' || rippingRef.current) return;
    // Any tap/click (<= 24px movement) or drag past 35% completes the rip cleanly
    if (drag.maxDelta <= 24 || drag.progress >= 0.35) {
      animateAutoRip();
    } else {
      setTear(0);
    }
  };

  // ---- Card stack peel & flick gesture ----
  const advanceCard = useCallback((dir: 'left' | 'right' = 'left', fromX = 0, fromY = 0) => {
    if (phase !== 'stack' || isFinal || !current) return;
    setExploded(false);
    setIsDraggingCard(false);
    setDragOffset({ x: 0, y: 0 });
    playCareerCue('cardFlick');

    // Launch ONLY the outgoing top card off-screen in the exact swipe direction while the card underneath rises cleanly in place.
    const nextIdx = index + 1;
    const seq = ++exitSeq.current;
    if (!still) {
      setExiting({ card: current, dir, startX: fromX, startY: fromY, serial: seq });
      timers.current.push(
        window.setTimeout(() => {
          setExiting((cur) => (cur?.serial === seq ? null : cur));
        }, 360),
      );
    }

    setIndex(nextIdx);
    chimeForCard(cards[nextIdx]);
    if (nextIdx === cards.length - 1) {
      notifyReachedFinal();
    }
  }, [cards, chimeForCard, current, index, isFinal, notifyReachedFinal, phase, still]);

  const resetPack = useCallback(() => {
    clearTimers();
    rippingRef.current = false;
    completedRef.current = false;
    setPhase('sealed');
    setTear(0);
    setStripGone(false);
    setIndex(0);
    setExiting(null);
    setIsDraggingCard(false);
    setDragOffset({ x: 0, y: 0 });
    setExploded(false);
    aimTilt(0.14, -0.1);
  }, [aimTilt, clearTimers]);

  // Modal keyboard support: Escape dismisses/finishes cleanly, ArrowRight advances stack.
  useEffect(() => {
    if (mode !== 'modal') return;
    const handleKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        if (phase === 'stack' && isFinal && onFinish) onFinish();
        else onClose?.();
      } else if (event.key === 'ArrowRight' && phase === 'stack' && !isFinal) {
        event.preventDefault();
        advanceCard('left');
      }
    };
    window.addEventListener('keydown', handleKey);
    return () => window.removeEventListener('keydown', handleKey);
  }, [advanceCard, isFinal, mode, onClose, onFinish, phase]);

  const onArenaKeyDown = (event: ReactKeyboardEvent<HTMLElement>) => {
    if (mode === 'modal') return;
    if (event.key === 'Escape' && onClose) {
      event.preventDefault();
      onClose();
    } else if (event.key === 'ArrowRight' && phase === 'stack' && !isFinal) {
      event.preventDefault();
      advanceCard('left');
    }
  };

  const onStageMove = (event: ReactPointerEvent<HTMLDivElement>) => {
    // Normalize pointer tilt against the active card (or sealed booster pack) itself rather than the entire screen
    // so moving the cursor across the card sweeps the full 3D rotation and foil light range.
    const targetEl = phase === 'stack' ? stackFrameRef.current : pouchRef.current;
    const box = targetEl?.getBoundingClientRect() ?? stageRef.current?.getBoundingClientRect();
    if (!box || box.width <= 0 || box.height <= 0) return;
    const halfW = box.width * 0.5;
    const halfH = box.height * 0.5;
    const nx = (event.clientX - (box.left + halfW)) / halfW;
    const ny = (event.clientY - (box.top + halfH)) / halfH;
    aimTilt(nx, ny);
  };

  const onCardDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (phase !== 'stack' || isFinal) return;
    event.currentTarget.setPointerCapture?.(event.pointerId);
    cardDrag.current = { startX: event.clientX, startY: event.clientY, dx: 0, dy: 0, dragging: true };
    setIsDraggingCard(true);
  };

  const onCardMove = (event: ReactPointerEvent<HTMLDivElement>) => {
    const drag = cardDrag.current;
    if (!drag || !drag.dragging) return;
    const dx = event.clientX - drag.startX;
    const dy = event.clientY - drag.startY;
    drag.dx = dx;
    drag.dy = dy;
    setDragOffset({ x: dx, y: dy * 0.35 });
  };

  const onCardUp = () => {
    const drag = cardDrag.current;
    cardDrag.current = null;
    setIsDraggingCard(false);
    if (!drag) return;
    const dist = Math.hypot(drag.dx, drag.dy);
    if (Math.abs(drag.dx) > 68) {
      advanceCard(drag.dx < 0 ? 'left' : 'right', drag.dx, drag.dy * 0.35);
    } else if (dist <= 24) {
      // Any clean click (even with slight mouse movement) flicks to the next card
      advanceCard('left', 0, 0);
    } else {
      setDragOffset({ x: 0, y: 0 });
    }
  };

  if (cards.length === 0 || !current) return null;

  const nextCard = cards[index + 1];
  const resolvedKicker = kicker
    ?? (waveLabel ? t('capsules.rip.kicker', { wave: waveLabel, cards: cardCountLabel }) : cardCountLabel);
  const resolvedCloseLabel = closeLabel ?? (mode === 'modal' ? t('capsules.rip.saveForLater') : t('capsules.rip.close'));
  const resolvedFinalLabel = primaryFinalLabel ?? t('capsules.rip.collect');
  const cardActions = renderCardActions?.(current);
  const HeadingTag = mode === 'modal' ? 'h1' : 'h2';

  const arenaStyle: CSSProperties = {
    ...(cabinetBody ? { '--cab-body': cabinetBody } : {}),
    ...(cabinetTrim ? { '--cab-trim': cabinetTrim } : {}),
  } as CSSProperties;

  const subParts = [
    current.setLabel,
    current.setProgress,
    cards.length > 1 ? t('capsules.rip.cardOf', { at: index + 1, count: cards.length }) : undefined,
  ].filter(Boolean);

  const liveAnnouncement = phase === 'stack'
    ? `${current.card}, ${subParts.join(', ')}`
    : phase === 'emerging'
      ? t('capsules.rip.revealing')
      : '';

  return (
    <section
      className={styles.arena}
      data-studio="obsidian"
      data-mode={mode}
      data-still={still || undefined}
      style={arenaStyle}
      aria-label={`${title} pack ripper`}
      onKeyDown={onArenaKeyDown}
    >
      <p className={styles.srOnly} aria-live="polite">{liveAnnouncement}</p>

      <header className={styles.topBar}>
        <div className={styles.brand}>
          <span className={styles.kicker}>{resolvedKicker}</span>
          <HeadingTag className={styles.heading}>
            <b>{title}</b>
          </HeadingTag>
        </div>

        <div className={styles.topTools}>
          {!onFinish && (
            <button type="button" className={styles.toolBtn} onClick={resetPack}>
              <RotateCcw size={14} aria-hidden="true" />
              {t('capsules.rip.reset')}
            </button>
          )}
          {onClose && (
            <button
              type="button"
              className={styles.toolBtn}
              onClick={onClose}
              aria-label={resolvedCloseLabel}
              title={resolvedCloseLabel}
            >
              {mode === 'modal' && <span>{resolvedCloseLabel}</span>}
              <X size={15} aria-hidden="true" />
            </button>
          )}
        </div>
      </header>

      <div
        ref={stageRef}
        className={styles.stage}
        onPointerMove={onStageMove}
        onPointerLeave={() => aimTilt(0.08, -0.06)}
      >
        {/* ---- PHASE 1 & 2: MYLAR FOIL BOOSTER POUCH ---- */}
        {(phase === 'sealed' || phase === 'emerging') && (
          <div className={styles.pouchWrap} data-phase={phase}>
            <div ref={pouchRef} className={styles.pouch}>
              {/* Peeking card edges inside the torn mouth (only mounted once the pack rips open so cards never leak while sealed) */}
              {phase === 'emerging' && (
                <div className={styles.peekStack} data-emerging>
                  {cards.slice(0, 4).reverse().map((card, i) => (
                    <div
                      key={card.id}
                      className={styles.peekCard}
                      style={{ '--peek-i': i } as CSSProperties}
                    >
                      <img src={card.art} alt="" draggable={false} />
                    </div>
                  ))}
                </div>
              )}

              {/* Torn/peeling top Mylar strip */}
              <button
                type="button"
                className={styles.topStrip}
                data-gone={stripGone || undefined}
                data-has-art={Boolean(packArt) || undefined}
                style={{ '--tear': tear } as CSSProperties}
                onPointerDown={onTearDown}
                onPointerMove={onTearMove}
                onPointerUp={onTearUp}
                onPointerCancel={onTearUp}
                onClick={() => {
                  if (phase === 'sealed' && !rippingRef.current) animateAutoRip();
                }}
                aria-label={t('capsules.rip.tearAria', { title })}
                autoFocus={mode === 'modal'}
              >
                {packArt && <img className={styles.packArtTop} src={packArt} alt="" draggable={false} />}
                <span className={styles.pouchPillow} aria-hidden="true" />
                <span className={styles.crimpTop} aria-hidden="true" />
                <span className={styles.tearTrack} aria-hidden="true">
                  <i className={styles.tearArrowLeft} />
                  <i className={styles.tearPerf} />
                  <i className={styles.tearArrowRight} />
                </span>
                <span className={styles.mylarCurl} aria-hidden="true" />
              </button>

              {/* Exposed crinkled silver inner lip */}
              <span
                className={styles.tornMouth}
                style={{ '--tear': tear } as CSSProperties}
                aria-hidden="true"
              />

              {/* Main glossy pouch body (clicking anywhere on the pack also opens it smoothly) */}
              <div
                className={styles.pouchBody}
                data-has-art={Boolean(packArt) || undefined}
                onClick={() => {
                  if (phase === 'sealed') animateAutoRip();
                }}
              >
                {packArt && <img className={styles.packArtBody} src={packArt} alt="" draggable={false} />}
                <span className={styles.pouchPillow} aria-hidden="true" />
                <span className={styles.pouchSheen} aria-hidden="true" />
                {!packArt && <span className={styles.pouchBorder} aria-hidden="true" />}
                {waveLabel && <span className={styles.pouchWave}>{waveLabel}</span>}
                {!packArt ? (
                  <div className={styles.emblem}>
                    <svg viewBox="0 0 120 120" className={styles.emblemSvg} aria-hidden="true">
                      <polygon points="60,10 104,54 60,110 16,54" fill="none" stroke="currentColor" strokeWidth="2.4" />
                      <polygon points="60,24 90,54 60,94 30,54" fill="currentColor" fillOpacity="0.16" stroke="currentColor" strokeWidth="1.6" />
                      <path d="M60 10 L60 110 M16 54 L104 54" stroke="currentColor" strokeWidth="1.1" strokeOpacity="0.55" />
                      <circle cx="60" cy="54" r="9" fill="currentColor" />
                    </svg>
                  </div>
                ) : (
                  <span className={styles.pouchArtSpacer} aria-hidden="true" />
                )}
                <div className={styles.pouchFooter} data-has-art={Boolean(packArt) || undefined}>
                  <span className={styles.pouchCode}>{title.toUpperCase()}</span>
                  <span className={styles.pouchMeta}>{cardCountLabel.toUpperCase()}</span>
                </div>
                <span className={styles.crimpBottom} aria-hidden="true" />
              </div>
            </div>

            <p className={styles.stagePrompt}>
              {phase === 'sealed' ? t('capsules.rip.tearPrompt') : t('capsules.rip.revealing')}
            </p>
          </div>
        )}

        {/* ---- PHASE 3: TACTILE 3D WEBGL2 CARD STACK ---- */}
        {phase === 'stack' && current && (
          <div className={styles.stackScene}>
            <div ref={stackFrameRef} className={styles.stackFrame}>
              {/* Dynamic floor cast shadow responding to 3D tilt */}
              <span className={styles.floorShadow} aria-hidden="true" />

              {/* Remaining cards peeking underneath the top card */}
              {nextCard && (
                <div className={styles.underCard} aria-hidden="true">
                  <img src={nextCard.art} alt="" draggable={false} />
                  {remaining > 1 && <span className={styles.stackEdge} />}
                </div>
              )}

              {/* Active top card keyed by id so newly revealed cards stay right in place and gently rise forward */}
              <div
                key={current.id}
                className={styles.activeWrap}
                data-dragging={isDraggingCard || undefined}
                data-exploded={exploded || undefined}
                data-final={isFinal || undefined}
                style={{
                  '--drag-x': `${dragOffset.x}px`,
                  '--drag-y': `${dragOffset.y}px`,
                  '--drag-rot': `${(dragOffset.x * 0.055).toFixed(2)}deg`,
                } as CSSProperties}
                onPointerDown={onCardDown}
                onPointerMove={onCardMove}
                onPointerUp={onCardUp}
                onPointerCancel={() => {
                  cardDrag.current = null;
                  setIsDraggingCard(false);
                  setDragOffset({ x: 0, y: 0 });
                }}
              >
                <div className={styles.cardTilt}>
                  <div className={styles.cardSurface} data-popout={Boolean(current.layers.fg || exploded) || undefined}>
                    <CardShaderStage
                      key={`${current.id}-${current.finish}`}
                      art={current.art}
                      alt={current.card}
                      treatment={current.treatment}
                      finish={current.finish}
                      layers={current.layers}
                      tiltRef={tiltRef}
                      exploded={exploded}
                      still={still}
                    />
                  </div>
                </div>
              </div>

              {/* Transient outgoing card flying cleanly off-screen in the exact swipe direction */}
              {exiting && (
                <div
                  key={exiting.serial}
                  className={styles.exitingCard}
                  data-dir={exiting.dir}
                  style={{
                    '--start-x': `${exiting.startX}px`,
                    '--start-y': `${exiting.startY}px`,
                    '--start-rot': `${(exiting.startX * 0.055).toFixed(2)}deg`,
                  } as CSSProperties}
                  aria-hidden="true"
                >
                  <img src={exiting.card.art} alt="" draggable={false} />
                  <CardTreatmentOverlay finish={exiting.card.finish} layers={exiting.card.layers} inheritLight />
                </div>
              )}
            </div>

            {/* Clean gallery HUD below the floating card */}
            <div className={styles.cardHud}>
              <div className={styles.cardMetaRow}>
                <span className={styles.serialTag}>{current.serial}</span>
                <span className={styles.rarityTag} data-rarity={current.rarity}>{current.rarity}</span>
                <span className={styles.finishTag}>{TREATMENT_LABELS[current.treatment]} · {FINISH_LABELS[current.finish]}</span>
                {current.machineDone && (
                  <span className={styles.milestoneTag}>{t('capsules.rip.machineDoneBadge')}</span>
                )}
                {!current.machineDone && current.setDone && (
                  <span className={styles.milestoneTag}>{t('capsules.rip.setDoneBadge')}</span>
                )}
              </div>
              <h3 className={styles.cardTitle}>{current.card}</h3>
              <p className={styles.cardSub}>{subParts.join(' · ')}</p>

              <div className={styles.actionBar}>
                {cardActions && <div className={styles.customActions}>{cardActions}</div>}

                {!isFinal ? (
                  <button
                    ref={primaryBtnRef}
                    type="button"
                    className={styles.primaryBtn}
                    onClick={() => advanceCard('left')}
                  >
                    {t('capsules.rip.nextCard', { remaining })}
                  </button>
                ) : onFinish ? (
                  <button
                    ref={primaryBtnRef}
                    type="button"
                    className={styles.primaryBtn}
                    onClick={onFinish}
                    aria-label={resolvedFinalLabel}
                  >
                    <Sparkles size={15} aria-hidden="true" />
                    {resolvedFinalLabel}
                  </button>
                ) : (
                  <button
                    ref={primaryBtnRef}
                    type="button"
                    className={styles.primaryBtn}
                    onClick={resetPack}
                  >
                    <Sparkles size={15} aria-hidden="true" />
                    {t('capsules.rip.ripAgain')}
                  </button>
                )}

                {hasLayers && (
                  <button
                    type="button"
                    className={styles.secondaryBtn}
                    aria-pressed={exploded}
                    onClick={() => setExploded((value) => !value)}
                  >
                    <Layers size={15} aria-hidden="true" />
                    {exploded ? t('capsules.rip.collapse3d') : t('capsules.rip.explode3d')}
                  </button>
                )}
              </div>

              <p className={styles.stagePrompt}>
                {isFinal ? t('capsules.rip.inspectHint') : t('capsules.rip.stackHint')}
              </p>
            </div>
          </div>
        )}
      </div>
    </section>
  );
}
