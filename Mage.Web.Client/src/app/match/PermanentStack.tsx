import {
  Anvil, ArrowUpToLine, Castle, Crosshair, Eye, EyeOff, Feather, FlaskConical, Footprints, HeartPulse, Lock, LockOpen, Shield, ShieldCheck,
  ShieldHalf, Skull, Sword, Swords, Users, Zap, type LucideIcon,
} from 'lucide-react';
import { memo, useEffect, useMemo, useRef, type CSSProperties, type PointerEvent as ReactPointerEvent } from 'react';
import { computedStats, type ComputedStats } from '../../core/game/cardStats';
import { roomDoors } from '../../core/game/rooms';
import { keywordEffects, keywordMarks, type KeywordEffect, type MarkedKeyword } from '../../core/game/keywords';
import type { PermanentView } from '../../protocol/generated/views';
import { useT } from '../i18n';
import { useSettings } from '../stores/settings';
import { CardFace } from '../ui/CardFace';
import { useResolvedCardStyle } from '../ui/cardStyles';
import { useCardStyleFxMode } from '../ui/cardTreatments/TableLightContext';
import { CounterBadges } from './CounterBadges';
import { ATTACHMENT_OFFSET_RATIO, cardKey, drawnCount, groupUnits, stackBadge, stackOffsetRatio, type PermanentGroup } from './boardModel';
import { useFlip } from './flip';
import './matchMessages';
import { useMatchUi } from './matchUi';
import { useStage } from './stageContext';
import { isMatchObjectKey, preventMatchObjectMouseFocus } from './keyboard';
import styles from './PermanentStack.module.css';

export interface PermanentStackProps {
  group: PermanentGroup;
  width: number;
  sleeve: string;
  clickable: ReadonlySet<string>;
  selected: ReadonlySet<string>;
  attacking: ReadonlySet<string>;
  blocking: ReadonlySet<string>;
  /** opponents' attackers slide toward the player, ours toward the opponent */
  forward: 1 | -1;
  /** a target is being chosen: the candidates stand out from merely playable cards */
  targeting?: boolean;
  onClick(id: string): void;
  /** queue multiple target clicks in sequence (batch selecting stacked tokens/permanents) */
  onBatchSelect?(ids: readonly string[]): void;
  /** the permanent just clicked, drawn pressed until the server answers */
  pending?: string | null;
  /** while blockers are declared: a creature dropped on an attacker blocks it (false when nothing was sent) */
  onBlockDrop?(blockerId: string, attackerId: string): boolean;
  /** what a dragged creature can be dropped on (attackers by default; planeswalkers and battles while attacking) */
  dropTargets?: ReadonlySet<string>;
  /** fan stacked cards wider (used when >20 creatures stay stacked during blocker mapping, #599) */
  spreadStacks?: boolean;
}

const CARD_RATIO = 88 / 63;
const DRAG_THRESHOLD = 12;

/** Deterministic stagger seed (0..1) from a permanent key so nearby foils sway organically out of phase. */
function hashSeed(input: string): number {
  let h = 2166136261;
  for (let i = 0; i < input.length; i++) {
    h ^= input.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return (h >>> 0) / 4294967295;
}

/** The drop target (an attacking creature, a planeswalker or battle to attack) under a screen point, if any. */
function attackerAt(x: number, y: number, targets: ReadonlySet<string>, self: string): string | null {
  for (const element of document.elementsFromPoint(x, y)) {
    const id = element.closest('[data-object-id]')?.getAttribute('data-object-id');
    if (id && id !== self && targets.has(id)) return id;
  }
  return null;
}

const KEYWORD_ICONS: Record<MarkedKeyword, LucideIcon> = {
  Flying: Feather,
  Reach: ArrowUpToLine,
  Menace: Users,
  Defender: Castle,
  'First strike': Sword,
  'Double strike': Swords,
  Deathtouch: Skull,
  Trample: Footprints,
  Lifelink: HeartPulse,
  Infect: FlaskConical,
  Vigilance: Eye,
  Haste: Zap,
  Indestructible: Anvil,
  Hexproof: EyeOff,
  Shroud: EyeOff,
  Ward: ShieldHalf,
  Protection: ShieldCheck,
  'Must be blocked': Crosshair,
};

/** The layer each keyword effect draws (PermanentStack.module.css); float moves the card itself. */
const FX_CLASS: Record<KeywordEffect, string> = {
  float: 'fxFloat',
  death: 'fxDeath',
  infect: 'fxInfect',
  dust: 'fxDust',
  life: 'fxLife',
  strike: 'fxStrike',
  doubleStrike: 'fxDoubleStrike',
  gold: 'fxGold',
  ward: 'fxWard',
  menace: 'fxMenace',
  haste: 'fxHaste',
};

/** A permanent (or a stack of identical lands/tokens) placed on the mat, with its attachments tucked behind. */
export const PermanentStack = memo(function PermanentStack(props: PermanentStackProps) {
  const { group, width, spreadStacks = false } = props;
  // members turn individually; the slot keeps room for a turned card so nothing shifts when one taps
  const stackOffset = width * stackOffsetRatio(group, spreadStacks);
  const attachOffset = width * ATTACHMENT_OFFSET_RATIO;
  const units = groupUnits(group, spreadStacks);
  const t = useT();
  const badge = stackBadge(group);
  const count = badge && (badge.open === undefined ? t('match.stack.count', badge) : t('match.stack.open', badge));
  const { clickable, selected, targeting, onBatchSelect } = props;
  const eligible = targeting && onBatchSelect && group.members.length > 1
    ? group.members.filter((member) => member.id && clickable.has(member.id))
    : [];
  const chosenInStack = eligible.filter((member) => selected.has(member.id!));
  const unselectedInStack = eligible.filter((member) => !selected.has(member.id!));

  // a pile draws a few of its cards: the next one to pick on top, and under them one that's chosen, to let go of; the
  // rest are where the top one is, for the arrows and effects that look for them
  const drawn = drawnCount(group);
  const hides = group.members.length > drawn;
  const members = hides ? pileOrder(group.members, clickable, selected, drawn) : group.members;
  const top = members[0];

  // the keyboard's focus goes on to the pile's top card when its own goes out of sight
  const slot = useRef<HTMLDivElement>(null);
  const focused = useRef<string | null>(null);
  useEffect(() => {
    if (!hides || !focused.current || document.activeElement !== document.body) return;
    if (members.slice(0, drawn).some((member) => member.id === focused.current)) return;
    const next = [...(slot.current?.querySelectorAll<HTMLElement>('[data-object-id][tabindex="0"]') ?? [])];
    next.find((element) => element.dataset.objectId === top.id)?.focus({ preventScroll: true });
  });

  return (
    <div
      ref={slot}
      className={styles.slot}
      style={{ width: width * units.width, height: width * units.height }}
      onFocus={(event) => { focused.current = (event.target as HTMLElement).dataset.objectId ?? null; }}
      // (React doesn't say so for a card taken off the board: that one is still remembered)
      onBlur={() => { focused.current = null; }}
    >
      {group.attachments.map((attachment, index) => (
        <PlacedCard
          key={cardKey(attachment)}
          permanent={attachment}
          {...props}
          left={(group.attachments.length - 1 - index) * attachOffset}
          top={0}
          depth={index}
        />
      ))}
      {hides && members.slice(drawn).map((member) => (
        <span
          key={member.id}
          className={styles.hidden}
          style={{ width, height: width * CARD_RATIO, left: top.tapped ? (width * CARD_RATIO - width) / 2 : 0 }}
          data-object-id={member.id}
          data-hidden=""
          aria-hidden="true"
        />
      ))}
      {members.slice(0, drawn).reverse().map((permanent, index, reversed) => (
        <PlacedCard
          key={cardKey(permanent)}
          permanent={permanent}
          {...props}
          left={group.attachments.length * attachOffset + (reversed.length - 1 - index) * stackOffset}
          top={group.attachments.length > 0 ? attachOffset : 0}
          depth={group.attachments.length + index}
          count={index === reversed.length - 1 ? count : null}
          pile={hides && index === reversed.length - 1 ? group.members.length : undefined}
        />
      ))}
      {eligible.length >= 2 && onBatchSelect && (
        <div
          className={styles.batchBar}
          role="group"
          aria-label={`Select multiple ${group.members[0]?.name ?? 'permanents'}`}
          onMouseDown={preventMatchObjectMouseFocus}
          onPointerDown={(event) => event.stopPropagation()}
          onClick={(event) => event.stopPropagation()}
        >
          <button
            type="button"
            className={styles.batchBtn}
            disabled={chosenInStack.length === 0}
            aria-label="Deselect one"
            onClick={() => {
              const last = chosenInStack[chosenInStack.length - 1]?.id;
              if (last) onBatchSelect([last]);
            }}
          >
            −
          </button>
          <span className={styles.batchCount}>{chosenInStack.length}/{eligible.length}</span>
          <button
            type="button"
            className={styles.batchBtn}
            disabled={unselectedInStack.length === 0}
            aria-label="Select one"
            onClick={() => {
              const next = unselectedInStack[0]?.id;
              if (next) onBatchSelect([next]);
            }}
          >
            +
          </button>
          {unselectedInStack.length >= 5 && (
            <button
              type="button"
              className={styles.batchBtn}
              aria-label="Select five"
              onClick={() => onBatchSelect(unselectedInStack.slice(0, 5).map((member) => member.id!))}
            >
              +5
            </button>
          )}
          <button
            type="button"
            className={styles.batchBtn}
            disabled={unselectedInStack.length === 0}
            aria-label="Select all in stack"
            onClick={() => onBatchSelect(unselectedInStack.map((member) => member.id!))}
          >
            All
          </button>
        </div>
      )}
    </div>
  );
});

/** A pile's members, those drawn first: the ones to pick next, with a chosen one kept among them. */
function pileOrder(members: readonly PermanentView[], clickable: ReadonlySet<string>, selected: ReadonlySet<string>, drawn: number): PermanentView[] {
  const chosen = members.filter((member) => selected.has(member.id!));
  const next = members.filter((member) => !selected.has(member.id!) && clickable.has(member.id!));
  const rest = members.filter((member) => !selected.has(member.id!) && !clickable.has(member.id!));
  // (the last one chosen: that's the one just tapped)
  const shown = chosen.slice(-1);
  const before = next.slice(0, drawn - shown.length);
  return [...before, ...shown, ...next.slice(before.length), ...chosen.slice(0, -1), ...rest];
}

interface PlacedCardProps extends PermanentStackProps {
  permanent: PermanentView;
  left: number;
  top: number;
  depth: number;
  count?: string | null;
  /** the top card of a pile: how many it stands for */
  pile?: number;
}

function PlacedCard({ permanent, width, sleeve, clickable, selected, attacking, blocking, forward, targeting, onClick, onBlockDrop, dropTargets, pending, left, top, depth, count, pile }: PlacedCardProps) {
  const ref = useRef<HTMLDivElement>(null);
  const foilStageRef = useRef<HTMLDivElement>(null);
  const id = permanent.id!;
  const t = useT();
  const tapped = !!permanent.tapped;
  const height = width * CARD_RATIO;
  const isClickable = clickable.has(id);
  const isSelected = selected.has(id);
  const isAttacking = attacking.has(id);
  const isBlocking = blocking.has(id);
  const setZoom = useMatchUi((state) => state.setZoom);
  // the source of a hovered stack ability, or of the question being asked (#227)
  const isSource = useMatchUi((state) => (state.sourceHover ?? state.promptSource) === id);
  const keywords = useMemo(() => keywordMarks(permanent), [permanent]);
  const effects = useMemo(() => keywordEffects(keywords), [keywords]);
  const motion = useSettings((state) => state.settings.animations);
  const fxMode = useCardStyleFxMode();
  const resolvedStyle = useResolvedCardStyle(permanent);
  const isTreatedShowcase = Boolean(resolvedStyle && (resolvedStyle.finish !== 'matte' || resolvedStyle.layers.fg));
  const swaySeed = useMemo(() => hashSeed(cardKey(permanent)), [permanent]);
  // fancy combat effects (#413): taps snap with a small overshoot, attackers lift off the mat
  const fancy = useSettings((state) => state.settings.combatFx) !== 'simple' && motion;
  useFlip(cardKey(permanent), ref, { rotation: tapped ? 90 : 0 });
  const stage = useStage();
  const setBlockDrag = useMatchUi((state) => state.setBlockDrag);
  // drag a creature onto an attacker to block it; a press without moving stays a click
  // a declared attacker can still be dragged onto a planeswalker or battle, to attack that instead
  const canDrag = !!onBlockDrop && isClickable && (!isAttacking || !!dropTargets);
  const gesture = useRef<{ startX: number; startY: number; moved: boolean } | null>(null);
  const suppressClick = useRef(false);
  // a card that leaves mid-drag (the board redrawn, the game over) never hears its pointer go up: drop the line
  useEffect(() => () => {
    if (gesture.current?.moved) setBlockDrag(null);
    gesture.current = null;
  }, [setBlockDrag]);

  function onPointerDown(event: ReactPointerEvent) {
    suppressClick.current = false;
    if (!canDrag || event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    gesture.current = { startX: event.clientX, startY: event.clientY, moved: false };
  }

  function clearHoverTilt() {
    const el = foilStageRef.current;
    if (!el) return;
    delete el.dataset.hoverTilt;
    el.style.removeProperty('--mx');
    el.style.removeProperty('--my');
    el.style.removeProperty('--card-lx');
    el.style.removeProperty('--card-ly');
  }

  function onPointerMove(event: ReactPointerEvent) {
    const current = gesture.current;
    if (current) {
      if (!current.moved && Math.hypot(event.clientX - current.startX, event.clientY - current.startY) / stage.scale > DRAG_THRESHOLD) {
        current.moved = true;
        clearHoverTilt();
        setZoom(null);
      }
      if (current.moved) setBlockDrag({ blockerId: id, attackerId: attackerAt(event.clientX, event.clientY, dropTargets ?? attacking, id) });
      return;
    }
    // Live pointer-driven 3D foil tilt right on the battlefield mat (zero React re-renders)
    if (!isTreatedShowcase || fxMode === 'still' || event.pointerType === 'touch') return;
    const host = ref.current;
    const stageEl = foilStageRef.current;
    if (!host || !stageEl) return;
    const box = host.getBoundingClientRect();
    if (box.width <= 0 || box.height <= 0) return;
    const rawX = Math.max(-1, Math.min(1, ((event.clientX - box.left) / box.width) * 2 - 1));
    const rawY = Math.max(-1, Math.min(1, ((event.clientY - box.top) / box.height) * 2 - 1));
    // When the permanent is rotated 90deg clockwise (tapped), map screen axes into card-local axes
    const nx = tapped ? rawY : rawX;
    const ny = tapped ? -rawX : rawY;
    stageEl.style.setProperty('--mx', nx.toFixed(3));
    stageEl.style.setProperty('--my', ny.toFixed(3));
    stageEl.style.setProperty('--card-lx', nx.toFixed(3));
    stageEl.style.setProperty('--card-ly', ny.toFixed(3));
    stageEl.dataset.hoverTilt = '';
  }

  function endDrag(event: ReactPointerEvent, drop: boolean) {
    const current = gesture.current;
    gesture.current = null;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId);
    if (!current?.moved) return;
    setBlockDrag(null);
    // the click that ends a drag is not a click on the card
    suppressClick.current = true;
    const attacker = drop ? attackerAt(event.clientX, event.clientY, dropTargets ?? attacking, id) : null;
    if (attacker) onBlockDrop?.(id, attacker);
  }

  const isCreature = (permanent.cardTypes ?? []).includes('CREATURE');
  const stats = isCreature ? computedStats(permanent) : null;
  const loyalty = permanent.loyalty || permanent.defense;
  const doors = roomDoors(permanent);
  // summoning sick: it can't attack or tap yet, so it dozes (the server's flag ignores haste; a hasty creature is awake)
  const asleep = isCreature && !!permanent.summoningSickness && !keywords.some((mark) => mark.name === 'Haste');
  const flying = effects.includes('float');
  const advance = isAttacking ? forward * height * 0.16 : isBlocking ? forward * height * 0.1 : 0;

  const style: CSSProperties = {
    width,
    height,
    left: left + (tapped ? (height - width) / 2 : 0),
    // turned in place around its centre, which stays at the slot middle
    top,
    zIndex: depth + 1,
    transform: `translateY(${advance}px) rotate(${tapped ? 90 : 0}deg)`,
    // how high a flier hovers grows with the card, so it reads at every board size
    ['--lift' as string]: `${Math.max(8, Math.round(height * 0.08))}px`,
    // a crowded row's small cards shrink their badges too, so they don't bury the neighbours
    ['--badge' as string]: Math.min(1, Math.max(0.7, width / 110)).toFixed(2),
  };

  return (
    <div
      ref={ref}
      className={[
        styles.card,
        isClickable ? styles.clickable : '',
        isClickable && targeting && !isSelected ? styles.target : '',
        isSelected ? styles.selected : '',
        isAttacking ? styles.attacking : '',
        fancy ? styles.snappy : '',
        fancy && isAttacking ? styles.lifted : '',
        pending === id ? styles.pending : '',
        isSource ? styles.source : '',
      ].join(' ')}
      style={style}
      role={isClickable ? 'button' : undefined}
      tabIndex={isClickable ? 0 : -1}
      onMouseDown={preventMatchObjectMouseFocus}
      aria-label={describe(permanent, { tapped, asleep, isAttacking, isBlocking, isSelected, keywords: keywords.map((mark) => (mark.gained ? `${mark.name.toLowerCase()} (gained)` : mark.name.toLowerCase())) }) + (isClickable && targeting && !isSelected ? ', can be targeted' : '') + (isSource ? ', source of the ability' : '') + (pile ? `, one of ${pile}` : '')}
      aria-pressed={isClickable ? isSelected : undefined}
      onClick={() => {
        if (suppressClick.current) {
          suppressClick.current = false;
          return;
        }
        if (isClickable) onClick(id);
      }}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={(event) => endDrag(event, true)}
      onPointerCancel={(event) => endDrag(event, false)}
      // the capture can go without a pointerup (another element took it, the window lost focus): end without dropping
      onLostPointerCapture={(event) => gesture.current && endDrag(event, false)}
      onKeyDown={(event) => {
        if (isClickable && isMatchObjectKey(event.nativeEvent)) {
          event.preventDefault();
          onClick(id);
        }
      }}
      onPointerEnter={(event) => {
        const ui = useMatchUi.getState();
        if (!gesture.current?.moved && !ui.blockDrag && !ui.dragging) setZoom({ card: permanent, x: event.clientX, y: event.clientY, sleeve });
      }}
      onPointerLeave={() => {
        clearHoverTilt();
        setZoom(null);
      }}
      data-object-id={id}
    >
      {/* the card's swing moves this layer (combatMotion.ts); its flights move the card, its hits the body */}
      <div className={styles.lunge} data-swing-body="">
      {flying && <span className={styles.flightShadow} data-still={motion ? undefined : ''} aria-hidden="true" />}
      <div className={[styles.body, flying ? styles.floating : '', asleep ? styles.asleep : '', tapped ? styles.tapped : ''].join(' ')} data-still={motion ? undefined : ''} data-hit-body="">
        {effects.map((effect) => <span key={effect} className={[styles.fx, styles[FX_CLASS[effect]]].join(' ')} aria-hidden="true" />)}
        {isTreatedShowcase && fxMode !== 'still' ? (
          <div
            ref={foilStageRef}
            className={[
              styles.foilStage,
              fxMode === 'fancy' && !targeting && !asleep && !isSelected && !tapped ? styles.foilSway : '',
              fxMode === 'fancy' && isAttacking ? styles.foilAttack : '',
            ].join(' ')}
            style={{
              '--sway-dur': `${(7.6 + swaySeed * 3.8).toFixed(2)}s`,
              '--sway-delay': `${(-swaySeed * 11).toFixed(2)}s`,
              '--sway-dir': swaySeed > 0.5 ? '1' : '-1',
            } as CSSProperties}
          >
            <div className={styles.foilTilt}>
              <CardFace
                card={permanent}
                sleeve={sleeve}
                size={width > 140 ? 'normal' : 'small'}
                tapped={tapped}
                entering
              />
            </div>
          </div>
        ) : (
          <CardFace
            card={permanent}
            sleeve={sleeve}
            size={width > 140 ? 'normal' : 'small'}
            tapped={tapped}
          />
        )}
      </div>

      <div className={styles.marks} style={{ transform: tapped ? 'rotate(-90deg)' : undefined }}>
        {isAttacking && <span className={[styles.mark, styles.markAttack].join(' ')} title="Attacking"><Swords size={13} aria-hidden="true" /></span>}
        {isBlocking && <span className={styles.mark} title="Blocking"><Shield size={13} aria-hidden="true" /></span>}
      </div>

      {asleep && (
        <span className={styles.sleep} style={{ transform: tapped ? 'rotate(-90deg)' : undefined }} data-still={motion ? undefined : ''} title="Summoning sick: it can't attack or tap until your next turn" aria-hidden="true">
          <span>z</span><span>z</span><span>Z</span>
        </span>
      )}

      {keywords.length > 0 && (
        // what it can do in combat, readable without the picture; granted keywords print solid
        <div className={styles.keywords} style={{ transform: tapped ? 'rotate(-90deg)' : undefined }} aria-hidden="true">
          {keywords.map((mark) => {
            const Icon = KEYWORD_ICONS[mark.name as MarkedKeyword];
            return (
              <span key={mark.name} className={mark.gained ? styles.keywordGained : styles.keyword} title={mark.gained ? `${mark.name} (gained from an effect)` : mark.name}>
                <Icon size={15} strokeWidth={2.4} />
              </span>
            );
          })}
        </div>
      )}

      <CounterBadges permanent={permanent} className={styles.counters} />

      {doors && (
        <ul className={styles.doors} style={{ transform: tapped ? 'rotate(-90deg)' : undefined }} aria-label={t('match.room.doors')}>
          {doors.map((door) => {
            const Icon = door.unlocked ? LockOpen : Lock;
            return (
              <li key={door.name} className={door.unlocked ? styles.doorUnlocked : styles.doorLocked} title={t(door.unlocked ? 'match.room.unlocked' : 'match.room.locked', { name: door.name })}>
                <Icon size={11} strokeWidth={2.6} aria-hidden="true" />
                <span>{door.name}</span>
              </li>
            );
          })}
        </ul>
      )}

      {isCreature && stats && (
        <span
          className={[
            styles.pt,
            stats.damaged || stats.powerTone === 'down' || stats.toughnessTone === 'down'
              ? styles.ptDown
              : stats.powerTone === 'up' || stats.toughnessTone === 'up'
                ? styles.ptUp
                : '',
          ].join(' ')}
          title={ptTitle(stats)}
          data-pt-plaque=""
        >
          <span className={styles[`stat_${stats.powerTone}`]}>{stats.power}</span>
          <span className={styles.statSep}>/</span>
          <span className={styles[`stat_${stats.toughnessTone}`]}>{stats.effectiveToughness}</span>
        </span>
      )}
      {!isCreature && loyalty && <span className={[styles.pt, styles.loyalty].join(' ')}>{loyalty}</span>}
      {count && <span className={styles.count} data-turned={tapped ? '' : undefined}>{count}</span>}
      </div>
    </div>
  );
}

function ptTitle(stats: ComputedStats): string | undefined {
  if (!stats.modified) return undefined;
  const parts: string[] = [];
  if (stats.printedPower !== undefined && stats.printedToughness !== undefined) {
    parts.push(`Printed ${stats.printedPower}/${stats.printedToughness}`);
  }
  if (stats.damage > 0) parts.push(`${stats.damage} damage`);
  return parts.length > 0 ? parts.join(', ') : undefined;
}

function describe(permanent: PermanentView, state: { tapped: boolean; asleep: boolean; isAttacking: boolean; isBlocking: boolean; isSelected: boolean; keywords: string[] }): string {
  const parts = [permanent.name ?? 'Permanent'];
  if ((permanent.cardTypes ?? []).includes('CREATURE')) {
    const stats = computedStats(permanent);
    if (stats) {
      const note = ptTitle(stats);
      parts.push(note ? `${stats.power}/${stats.effectiveToughness} (${note.toLowerCase()})` : `${stats.power}/${stats.effectiveToughness}`);
    }
  }
  parts.push(...state.keywords);
  for (const door of roomDoors(permanent) ?? []) parts.push(`${door.name} ${door.unlocked ? 'unlocked' : 'locked'}`);
  if (state.tapped) parts.push('tapped');
  if (state.asleep) parts.push('summoning sick');
  if (state.isAttacking) parts.push('attacking');
  if (state.isBlocking) parts.push('blocking');
  if (state.isSelected) parts.push('chosen');
  return parts.join(', ');
}
