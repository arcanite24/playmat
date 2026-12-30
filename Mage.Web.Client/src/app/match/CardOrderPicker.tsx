import {
  ArrowDownWideNarrow,
  ArrowLeftRight,
  ArrowRight,
  ArrowUpNarrowWide,
  ChevronLeft,
  ChevronRight,
  ChevronsLeft,
  ChevronsRight,
  GripHorizontal,
  Layers,
  RotateCcw,
} from 'lucide-react';
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
} from 'react';
import { isStackAbility } from '../../core/game/cards';
import {
  hasMixedLandsAndSpells,
  moveItem,
  reverseItems,
  sortCardsByMana,
  sortLandsLast,
  type CardOrderSpec,
} from '../../core/game/cardOrder';
import { stripMarkup } from '../../core/game/prompt';
import type { CardView } from '../../protocol/generated/views';
import { AbilityCard } from '../ui/AbilityCard';
import { Button } from '../ui/Button';
import { CardFace } from '../ui/CardFace';
import { useMatchUi } from './matchUi';
import styles from './CardOrderPicker.module.css';

export interface CardOrderPickerProps {
  spec: CardOrderSpec;
  cards: readonly CardView[];
  sleeve: string;
  headline: string;
  footer?: ReactNode;
  peeking?: boolean;
  onPeekChange?(peeking: boolean): void;
  onConfirm(orderedCards: readonly CardView[]): void;
}

interface DragState {
  pointerId: number;
  cardId: string;
  fromIndex: number;
  targetIndex: number;
  startX: number;
  startY: number;
  startScrollLeft: number;
  lastClientX: number;
  lastClientY: number;
  originOrder: CardView[];
  handle: HTMLElement;
}

function cardLabel(card: CardView): string {
  if (isStackAbility(card)) {
    const rules = (card.rules ?? []).map(stripMarkup).join(' ');
    return `${card.sourceCard?.name ?? card.name ?? 'Ability'}: ${rules}`.trim();
  }
  return card.name ?? 'Card';
}

function idsKey(cards: readonly CardView[]): string {
  return cards.map((c) => c.id ?? '').join('|');
}

function sortedIdsKey(cards: readonly CardView[]): string {
  return cards.map((c) => c.id ?? '').sort().join('|');
}

function reducedMotion(): boolean {
  return typeof window !== 'undefined' && window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
}

/**
 * Grouped drag-and-drop ordering sheet for top/bottom of library and simultaneous triggers.
 * Supports pointer drag with edge auto-scroll, keyboard grab-move-drop, per-card quick move buttons,
 * and one-click shortcut sorts, then submits the final sequence to the server automatically.
 */
export function CardOrderPicker({
  spec,
  cards,
  sleeve,
  headline,
  footer,
  peeking,
  onPeekChange,
  onConfirm,
}: CardOrderPickerProps) {
  const [localPeek, setLocalPeek] = useState(false);
  const hidden = peeking ?? localPeek;
  const setHidden = onPeekChange ?? setLocalPeek;

  const setZoom = useMatchUi((state) => state.setZoom);

  // Keep local ordered list synced when the card set itself changes (e.g. a brand-new ordering prompt)
  const incomingSetKey = `${spec.kind}:${sortedIdsKey(cards)}`;
  const [orderState, setOrderState] = useState<{ setKey: string; ordered: CardView[] }>(() => ({
    setKey: incomingSetKey,
    ordered: [...cards],
  }));
  const ordered = useMemo(
    () => (orderState.setKey === incomingSetKey ? orderState.ordered : [...cards]),
    [orderState, incomingSetKey, cards],
  );

  const isDirty = useMemo(() => idsKey(ordered) !== idsKey(cards), [ordered, cards]);
  const showManaShortcuts = spec.kind !== 'triggers' && ordered.length >= 2;
  const showLandsLast = showManaShortcuts && hasMixedLandsAndSpells(ordered);

  const [grabbedId, setGrabbedId] = useState<string | null>(null);
  const [draggingId, setDraggingId] = useState<string | null>(null);
  const [announcement, setAnnouncement] = useState('');
  const preGrabOrder = useRef<CardView[] | null>(null);
  const pendingFocus = useRef<{ cardId: string; kind: 'handle' | 'left' | 'right' } | null>(null);
  const prevRects = useRef<Map<string, DOMRect>>(new Map());
  const railRef = useRef<HTMLUListElement>(null);
  const slotRefs = useRef<Map<string, HTMLLIElement>>(new Map());
  const handleRefs = useRef<Map<string, HTMLElement>>(new Map());
  const moveBtnRefs = useRef<Map<string, HTMLButtonElement>>(new Map());
  const dragRef = useRef<DragState | null>(null);
  const rafRef = useRef<number | null>(null);
  const announceTimer = useRef<ReturnType<typeof setTimeout> | null>(null);

  const announce = useCallback((message: string) => {
    setAnnouncement('');
    if (announceTimer.current) clearTimeout(announceTimer.current);
    announceTimer.current = setTimeout(() => setAnnouncement(message), 40);
  }, []);

  useEffect(() => () => {
    if (announceTimer.current) clearTimeout(announceTimer.current);
    if (rafRef.current !== null) cancelAnimationFrame(rafRef.current);
  }, []);

  const captureRects = useCallback(() => {
    const rects = new Map<string, DOMRect>();
    for (const [id, el] of slotRefs.current) {
      rects.set(id, el.getBoundingClientRect());
    }
    prevRects.current = rects;
  }, []);

  const applyOrder = useCallback((next: CardView[], message?: string) => {
    captureRects();
    setOrderState({ setKey: incomingSetKey, ordered: next });
    if (message) announce(message);
  }, [captureRects, incomingSetKey, announce]);

  // FLIP glide animation after every reorder, plus focus restoration when a move triggers a boundary disable
  useLayoutEffect(() => {
    const rects = prevRects.current;
    if (rects.size > 0 && !reducedMotion()) {
      for (const card of ordered) {
        const id = card.id ?? '';
        const el = slotRefs.current.get(id);
        const old = rects.get(id);
        if (!el || !old) continue;
        const now = el.getBoundingClientRect();
        const dx = old.left - now.left;
        const dy = old.top - now.top;
        if (Math.abs(dx) < 1 && Math.abs(dy) < 1) continue;
        el.animate?.(
          [{ translate: `${dx}px ${dy}px` }, { translate: '0 0' }],
          { duration: 210, easing: 'cubic-bezier(0.2, 0.85, 0.25, 1)' },
        );
      }
      prevRects.current = new Map();
    }
    if (pendingFocus.current) {
      const { cardId, kind } = pendingFocus.current;
      pendingFocus.current = null;
      const idx = ordered.findIndex((c) => c.id === cardId);
      const slot = slotRefs.current.get(cardId);
      slot?.scrollIntoView?.({ block: 'nearest', inline: 'nearest' });
      if (kind === 'handle') {
        handleRefs.current.get(cardId)?.focus({ preventScroll: true });
      } else if (kind === 'left') {
        const btn = idx === 0
          ? moveBtnRefs.current.get(`${cardId}:right`)
          : moveBtnRefs.current.get(`${cardId}:left`);
        btn?.focus({ preventScroll: true });
      } else {
        const btn = idx === ordered.length - 1
          ? moveBtnRefs.current.get(`${cardId}:left`)
          : moveBtnRefs.current.get(`${cardId}:right`);
        btn?.focus({ preventScroll: true });
      }
    }
  }, [ordered]);

  const clearDropMarker = useCallback(() => {
    const rail = railRef.current;
    if (!rail) return;
    delete rail.dataset.drop;
    delete rail.dataset.dragging;
    rail.style.removeProperty('--drop-x');
    rail.style.removeProperty('--drop-y');
    rail.style.removeProperty('--drop-h');
  }, []);

  const computeDropTarget = useCallback((clientX: number): { targetIndex: number; markerX: number; markerY: number; markerH: number } => {
    const rail = railRef.current;
    if (!rail || ordered.length === 0) {
      return { targetIndex: 0, markerX: clientX, markerY: 0, markerH: 240 };
    }
    const railRect = rail.getBoundingClientRect();
    const clampedX = Math.min(Math.max(clientX, railRect.left), railRect.right);
    const pointerInRail = clampedX - railRect.left - rail.clientLeft + rail.scrollLeft;

    let targetIndex = ordered.length;
    for (let i = 0; i < ordered.length; i++) {
      const id = ordered[i].id ?? '';
      const slot = slotRefs.current.get(id);
      if (!slot) continue;
      const midpoint = slot.offsetLeft + slot.offsetWidth / 2;
      if (pointerInRail < midpoint) {
        targetIndex = i;
        break;
      }
    }

    const firstSlot = slotRefs.current.get(ordered[0].id ?? '');
    const markerY = firstSlot ? firstSlot.getBoundingClientRect().top : railRect.top + 16;
    const markerH = firstSlot ? firstSlot.getBoundingClientRect().height : railRect.height - 32;

    let markerX = railRect.left + 12;
    if (targetIndex === 0) {
      const next = slotRefs.current.get(ordered[0].id ?? '');
      if (next) markerX = next.getBoundingClientRect().left - 9;
    } else if (targetIndex >= ordered.length) {
      const prev = slotRefs.current.get(ordered[ordered.length - 1].id ?? '');
      if (prev) markerX = prev.getBoundingClientRect().right + 9;
    } else {
      const prev = slotRefs.current.get(ordered[targetIndex - 1].id ?? '');
      const next = slotRefs.current.get(ordered[targetIndex].id ?? '');
      if (prev && next) markerX = (prev.getBoundingClientRect().right + next.getBoundingClientRect().left) / 2;
    }
    return { targetIndex, markerX, markerY, markerH };
  }, [ordered]);

  const updateDropMarker = useCallback((clientX: number) => {
    const rail = railRef.current;
    const drag = dragRef.current;
    if (!rail || !drag) return;
    const { targetIndex, markerX, markerY, markerH } = computeDropTarget(clientX);
    drag.targetIndex = targetIndex;
    // Skip no-op markers when hovering over the item's own slot
    if (targetIndex === drag.fromIndex || targetIndex === drag.fromIndex + 1) {
      delete rail.dataset.drop;
      return;
    }
    rail.dataset.drop = 'true';
    rail.style.setProperty('--drop-x', `${markerX.toFixed(1)}px`);
    rail.style.setProperty('--drop-y', `${markerY.toFixed(1)}px`);
    rail.style.setProperty('--drop-h', `${markerH.toFixed(1)}px`);
  }, [computeDropTarget]);

  const finishPointerDrag = useCallback((commit: boolean) => {
    const drag = dragRef.current;
    if (!drag) return;
    dragRef.current = null;
    if (rafRef.current !== null) {
      cancelAnimationFrame(rafRef.current);
      rafRef.current = null;
    }
    const slot = slotRefs.current.get(drag.cardId);
    if (slot) {
      slot.style.translate = '';
    }
    clearDropMarker();
    setDraggingId(null);

    if (drag.handle.hasPointerCapture?.(drag.pointerId)) {
      try {
        drag.handle.releasePointerCapture(drag.pointerId);
      } catch {
        // Ignore if capture was already dropped
      }
    }

    if (!commit) {
      announce('Reorder canceled.');
      return;
    }

    const toIndex = drag.targetIndex > drag.fromIndex ? drag.targetIndex - 1 : drag.targetIndex;
    if (toIndex !== drag.fromIndex) {
      const next = moveItem(drag.originOrder, drag.fromIndex, toIndex);
      const card = drag.originOrder[drag.fromIndex];
      pendingFocus.current = { cardId: drag.cardId, kind: 'handle' };
      applyOrder(next, `Moved ${cardLabel(card)} to position ${toIndex + 1} of ${next.length}.`);
    }
  }, [clearDropMarker, announce, applyOrder]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && dragRef.current) {
        event.preventDefault();
        event.stopPropagation();
        finishPointerDrag(false);
        return;
      }
      if ((event.ctrlKey || event.metaKey || event.altKey) && event.key === 'Enter' && !hidden && !grabbedId && !dragRef.current) {
        event.preventDefault();
        onConfirm(ordered);
      }
    };
    window.addEventListener('keydown', onKeyDown, true);
    return () => window.removeEventListener('keydown', onKeyDown, true);
  }, [finishPointerDrag, hidden, grabbedId, onConfirm, ordered]);

  const startAutoScroll = useCallback(() => {
    if (rafRef.current !== null) return;
    let lastTime = performance.now();
    const tick = (now: number) => {
      const drag = dragRef.current;
      const rail = railRef.current;
      if (!drag || !rail) {
        rafRef.current = null;
        return;
      }
      const dt = Math.min(48, now - lastTime);
      lastTime = now;
      const rect = rail.getBoundingClientRect();
      const edge = Math.min(110, rect.width / 3);
      let speed = 0;
      if (drag.lastClientX < rect.left + edge) {
        speed = -Math.min(1.4, (rect.left + edge - drag.lastClientX) / edge);
      } else if (drag.lastClientX > rect.right - edge) {
        speed = Math.min(1.4, (drag.lastClientX - (rect.right - edge)) / edge);
      }
      if (speed !== 0) {
        rail.scrollLeft += speed * dt * 0.85;
        const slot = slotRefs.current.get(drag.cardId);
        if (slot) {
          const dx = drag.lastClientX - drag.startX + (rail.scrollLeft - drag.startScrollLeft);
          const dy = drag.lastClientY - drag.startY;
          slot.style.translate = `${dx.toFixed(1)}px ${dy.toFixed(1)}px`;
        }
        updateDropMarker(drag.lastClientX);
      }
      rafRef.current = requestAnimationFrame(tick);
    };
    rafRef.current = requestAnimationFrame(tick);
  }, [updateDropMarker]);

  const onHandlePointerDown = (card: CardView, index: number) => (event: ReactPointerEvent<HTMLElement>) => {
    if (event.button !== 0 || dragRef.current || !card.id) return;
    setZoom(null);
    setGrabbedId(null);
    preGrabOrder.current = null;
    const handle = event.currentTarget;
    handle.setPointerCapture?.(event.pointerId);
    const rail = railRef.current;
    if (rail) rail.dataset.dragging = 'true';
    dragRef.current = {
      pointerId: event.pointerId,
      cardId: card.id,
      fromIndex: index,
      targetIndex: index,
      startX: event.clientX,
      startY: event.clientY,
      startScrollLeft: rail?.scrollLeft ?? 0,
      lastClientX: event.clientX,
      lastClientY: event.clientY,
      originOrder: [...ordered],
      handle,
    };
    setDraggingId(card.id);
    startAutoScroll();
  };

  const onHandlePointerMove = (event: ReactPointerEvent<HTMLElement>) => {
    const drag = dragRef.current;
    if (!drag || drag.pointerId !== event.pointerId) return;
    drag.lastClientX = event.clientX;
    drag.lastClientY = event.clientY;
    const rail = railRef.current;
    const slot = slotRefs.current.get(drag.cardId);
    if (slot) {
      const dx = event.clientX - drag.startX + ((rail?.scrollLeft ?? 0) - drag.startScrollLeft);
      const dy = event.clientY - drag.startY;
      slot.style.translate = `${dx.toFixed(1)}px ${dy.toFixed(1)}px`;
    }
    updateDropMarker(event.clientX);
  };

  const onHandlePointerUp = (event: ReactPointerEvent<HTMLElement>) => {
    if (!dragRef.current || dragRef.current.pointerId !== event.pointerId) return;
    finishPointerDrag(true);
  };

  const onHandlePointerCancel = (event: ReactPointerEvent<HTMLElement>) => {
    if (!dragRef.current || dragRef.current.pointerId !== event.pointerId) return;
    finishPointerDrag(false);
  };

  const onHandleKeyDown = (card: CardView, index: number) => (event: ReactKeyboardEvent<HTMLElement>) => {
    const id = card.id ?? '';
    if (!id) return;
    const isGrabbed = grabbedId === id;
    if (event.key === ' ' || event.key === 'Enter') {
      event.preventDefault();
      event.stopPropagation();
      if (isGrabbed) {
        setGrabbedId(null);
        preGrabOrder.current = null;
        announce(`Dropped ${cardLabel(card)} at position ${index + 1} of ${ordered.length}.`);
      } else {
        preGrabOrder.current = [...ordered];
        setGrabbedId(id);
        announce(`Grabbed ${cardLabel(card)} at position ${index + 1} of ${ordered.length}. Use Left and Right arrows to move, Space to drop, Escape to cancel.`);
      }
      return;
    }
    if (!isGrabbed) return;
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      if (preGrabOrder.current) {
        pendingFocus.current = { cardId: id, kind: 'handle' };
        applyOrder(preGrabOrder.current, `Canceled moving ${cardLabel(card)}. Restored original order.`);
      }
      setGrabbedId(null);
      preGrabOrder.current = null;
      return;
    }
    let toIndex = index;
    if (event.key === 'ArrowLeft') toIndex = Math.max(0, index - 1);
    else if (event.key === 'ArrowRight') toIndex = Math.min(ordered.length - 1, index + 1);
    else if (event.key === 'Home') toIndex = 0;
    else if (event.key === 'End') toIndex = ordered.length - 1;
    else return;
    event.preventDefault();
    event.stopPropagation();
    if (toIndex !== index) {
      pendingFocus.current = { cardId: id, kind: 'handle' };
      applyOrder(moveItem(ordered, index, toIndex), `Moved ${cardLabel(card)} to position ${toIndex + 1} of ${ordered.length}.`);
    }
  };

  const quickMove = (card: CardView, fromIndex: number, toIndex: number, focusKind: 'left' | 'right') => {
    if (toIndex === fromIndex || !card.id) return;
    pendingFocus.current = { cardId: card.id, kind: focusKind };
    applyOrder(moveItem(ordered, fromIndex, toIndex), `Moved ${cardLabel(card)} to position ${toIndex + 1} of ${ordered.length}.`);
  };

  if (hidden) {
    return (
      <div className={styles.peek}>
        <Button variant="decision" onClick={() => setHidden(false)}>Back to choice</Button>
      </div>
    );
  }

  return (
    <div className={styles.scrim} role="dialog" aria-modal="true" aria-label={spec.title}>
      <div className={styles.panel}>
        <header className={styles.head}>
          <h2 className={styles.title}>{spec.title}</h2>
          <Button variant="quiet" size="sm" onClick={() => setHidden(true)}>See the board</Button>
        </header>

        <p className={styles.subtitle}>{spec.subtitle || headline}</p>

        <div className={styles.toolbar} role="toolbar" aria-label="Ordering shortcuts">
          <Button
            variant="quiet"
            size="sm"
            icon={<ArrowLeftRight size={15} aria-hidden="true" />}
            onClick={() => applyOrder(reverseItems(ordered), ordered.length === 2 ? 'Swapped cards.' : 'Reversed card order.')}
          >
            {ordered.length === 2 ? 'Swap' : 'Reverse'}
          </Button>
          {showManaShortcuts && (
            <>
              <Button
                variant="quiet"
                size="sm"
                icon={<ArrowUpNarrowWide size={15} aria-hidden="true" />}
                onClick={() => applyOrder(sortCardsByMana(ordered, 'asc'), 'Sorted low to high mana value.')}
              >
                Low to high mana
              </Button>
              <Button
                variant="quiet"
                size="sm"
                icon={<ArrowDownWideNarrow size={15} aria-hidden="true" />}
                onClick={() => applyOrder(sortCardsByMana(ordered, 'desc'), 'Sorted high to low mana value.')}
              >
                High to low mana
              </Button>
            </>
          )}
          {showLandsLast && (
            <Button
              variant="quiet"
              size="sm"
              icon={<Layers size={15} aria-hidden="true" />}
              onClick={() => applyOrder(sortLandsLast(ordered), 'Moved lands to the end.')}
            >
              Lands last
            </Button>
          )}
          <Button
            variant="quiet"
            size="sm"
            disabled={!isDirty}
            icon={<RotateCcw size={15} aria-hidden="true" />}
            onClick={() => applyOrder([...cards], 'Reset to original order.')}
          >
            Reset
          </Button>
        </div>

        <div className={styles.directionTrack} aria-hidden="true">
          <span className={[styles.anchorPill, styles.anchorStart].join(' ')}>{spec.startLabel}</span>
          <span className={styles.directionLine} />
          <ArrowRight size={16} className={styles.directionArrow} />
          <span className={[styles.anchorPill, styles.anchorEnd].join(' ')}>{spec.endLabel}</span>
        </div>

        <ul ref={railRef} className={styles.rail} aria-label={spec.title}>
          {ordered.map((card, index) => {
            const id = card.id ?? String(index);
            const isFirst = index === 0;
            const isLast = index === ordered.length - 1;
            const isGrabbed = grabbedId === id;
            const isPointerDragging = draggingId === id;
            const label = cardLabel(card);
            const badgeText = isFirst
              ? `#1 · ${spec.firstBadge}`
              : isLast
                ? `#${index + 1} · ${spec.lastBadge}`
                : `#${index + 1}`;
            const ability = isStackAbility(card) ? card : null;
            return (
              <li
                key={id}
                ref={(el) => {
                  if (el) slotRefs.current.set(id, el);
                  else slotRefs.current.delete(id);
                }}
                className={styles.slot}
                data-card-id={id}
                data-grabbed={isGrabbed ? 'true' : undefined}
                data-pointer-dragging={isPointerDragging ? 'true' : undefined}
              >
                <span className={[styles.badge, isFirst ? styles.badgeFirst : isLast ? styles.badgeLast : ''].join(' ')}>
                  {badgeText}
                </span>

                <button
                  ref={(el) => {
                    if (el) handleRefs.current.set(id, el);
                    else handleRefs.current.delete(id);
                  }}
                  type="button"
                  className={styles.handle}
                  aria-pressed={isGrabbed}
                  aria-label={`${label}, position ${index + 1} of ${ordered.length}. Press Space to reorder or drag.`}
                  onPointerDown={onHandlePointerDown(card, index)}
                  onPointerMove={onHandlePointerMove}
                  onPointerUp={onHandlePointerUp}
                  onPointerCancel={onHandlePointerCancel}
                  onLostPointerCapture={() => {
                    if (dragRef.current && dragRef.current.cardId === id) {
                      finishPointerDrag(false);
                    }
                  }}
                  onKeyDown={onHandleKeyDown(card, index)}
                  onBlur={() => {
                    if (grabbedId === id && !pendingFocus.current) {
                      setGrabbedId(null);
                      preGrabOrder.current = null;
                    }
                  }}
                  onPointerEnter={(event) => {
                    if (event.pointerType !== 'touch' && !dragRef.current) {
                      setZoom({ card, x: event.clientX, y: event.clientY, sleeve, anchor: event.currentTarget });
                    }
                  }}
                  onPointerLeave={() => setZoom(null)}
                >
                  <div className={styles.cardFrame}>
                    {ability ? <AbilityCard ability={ability} sleeve={sleeve} /> : <CardFace card={card} sleeve={sleeve} size="normal" />}
                    <span className={styles.gripChip} aria-hidden="true">
                      <GripHorizontal size={15} />
                    </span>
                  </div>
                </button>

                <p className={styles.keyHint} aria-hidden="true">
                  {isGrabbed ? 'Arrows move · Space drop · Esc cancel' : 'Space to reorder'}
                </p>

                <div className={styles.quickMoves} role="group" aria-label={`Move ${label}`}>
                  <button
                    type="button"
                    className={styles.moveBtn}
                    disabled={isFirst}
                    aria-label={`Move ${label} to first`}
                    title="Move to first"
                    onClick={() => quickMove(card, index, 0, 'left')}
                  >
                    <ChevronsLeft size={15} aria-hidden="true" />
                  </button>
                  <button
                    ref={(el) => {
                      if (el) moveBtnRefs.current.set(`${id}:left`, el);
                      else moveBtnRefs.current.delete(`${id}:left`);
                    }}
                    type="button"
                    className={styles.moveBtn}
                    disabled={isFirst}
                    aria-label={`Move ${label} left`}
                    title="Move left"
                    onClick={() => quickMove(card, index, index - 1, 'left')}
                  >
                    <ChevronLeft size={15} aria-hidden="true" />
                  </button>
                  <button
                    ref={(el) => {
                      if (el) moveBtnRefs.current.set(`${id}:right`, el);
                      else moveBtnRefs.current.delete(`${id}:right`);
                    }}
                    type="button"
                    className={styles.moveBtn}
                    disabled={isLast}
                    aria-label={`Move ${label} right`}
                    title="Move right"
                    onClick={() => quickMove(card, index, index + 1, 'right')}
                  >
                    <ChevronRight size={15} aria-hidden="true" />
                  </button>
                  <button
                    type="button"
                    className={styles.moveBtn}
                    disabled={isLast}
                    aria-label={`Move ${label} to last`}
                    title="Move to last"
                    onClick={() => quickMove(card, index, ordered.length - 1, 'right')}
                  >
                    <ChevronsRight size={15} aria-hidden="true" />
                  </button>
                </div>
              </li>
            );
          })}
        </ul>

        <div className={styles.srOnly} role="status" aria-live="polite">
          {announcement}
        </div>

        <footer className={styles.foot}>
          {footer}
          <div className={styles.footRight}>
            <Button variant="decision" size="lg" onClick={() => onConfirm(ordered)}>
              Confirm order
            </Button>
          </div>
        </footer>
      </div>
    </div>
  );
}
