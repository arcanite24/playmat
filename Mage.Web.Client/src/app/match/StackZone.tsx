import { Check } from 'lucide-react';
import { useMemo, useRef, type CSSProperties } from 'react';
import type { CardView, GameView } from '../../protocol/generated/views';
import { isStackAbility } from '../../core/game/cards';
import { stackSourceId } from '../../core/game/promptSource';
import { groupStackItems, stackPriorityStates } from '../../core/game/stackBatch';
import { describeStackTargets } from '../../core/game/stackTargets';
import { AbilityCard } from '../ui/AbilityCard';
import { CardFace } from '../ui/CardFace';
import { useCardStyleFxMode } from '../ui/cardTreatments/TableLightContext';
import { zoneKeys } from './boardModel';
import { useFlip } from './flip';
import { isMatchObjectKey, preventMatchObjectMouseFocus } from './keyboard';
import { useMatchUi } from './matchUi';
import styles from './StackZone.module.css';

export interface StackZoneProps {
  /** top of the stack first */
  items: CardView[];
  view?: GameView | null;
  scale?: number;
  clickable: ReadonlySet<string>;
  selected: ReadonlySet<string>;
  sleeveOf(card: CardView): string;
  onClick(id: string): void;
  /** opponents' spells fly in from their hidden hand */
  originOf(card: CardView): string | undefined;
  /** where the stack makes room while you choose targets (matchLayout's `stackAside`), unless you choose on the stack itself */
  aside?: { top: number; width: number } | null;
}

/** Spells and abilities waiting to resolve, stacked at the right of the table; the top one resolves first. */
export function StackZone({ items, view, scale = 1, clickable, selected, sleeveOf, onClick, originOf, aside: room }: StackZoneProps) {
  // a spell keeps its card's identity (abilities have no card of their own): it is the card that left the hand
  const groups = useMemo(() => groupStackItems(items, clickable, selected), [items, clickable, selected]);
  const keys = useMemo(() => zoneKeys(groups.map((group) => (isStackAbility(group.lead) ? { id: group.lead.id } : group.lead))), [groups]);
  const hoveredStackId = useMatchUi((state) => state.hoveredStackId);
  const focused = (hoveredStackId ? items.find((item) => item.id === hoveredStackId) : null) ?? items[0] ?? null;
  const summary = useMemo(() => describeStackTargets(focused, view), [focused, view]);
  const priorityRow = useMemo(() => stackPriorityStates(view?.players), [view?.players]);
  if (items.length === 0) return null;
  // a counterspell's targets keep the bigger cards, each peeking out below the one above it
  const aside = items.some((item) => clickable.has(item.id!)) ? null : room;
  const showTargets = !aside && (summary.hasModes || summary.targetCount >= 2);
  return (
    <section
      className={[styles.zone, aside ? styles.aside : ''].join(' ')}
      style={
        aside
          ? ({ '--stack-scale': scale, '--aside-top': `${aside.top}px`, '--aside-width': `${aside.width}px` } as CSSProperties)
          : ({ '--stack-scale': scale } as CSSProperties)
      }
      aria-label={`Stack, ${items.length} ${items.length === 1 ? 'object' : 'objects'}`}
    >
      {showTargets && summary.lines.length > 0 && (
        <div className={styles.targetCard} aria-label="Chosen modes and targets">
          <ul className={styles.targetList}>
            {summary.lines.map((line, idx) => (
              <li key={idx} className={styles.targetRow}>
                {line.index !== null && <span className={styles.targetNum}>{line.index}</span>}
                <span className={styles.targetBody}>
                  {line.effect && <span className={styles.targetEffect}>{line.effect}</span>}
                  {line.targetName && <strong className={styles.targetName}>{line.effect ? `→ ${line.targetName}` : line.targetName}</strong>}
                </span>
              </li>
            ))}
          </ul>
        </div>
      )}
      <div className={styles.header}>
        <h2 className={styles.label}>Stack</h2>
        {priorityRow.length > 0 && (
          <ul className={styles.priorityList} aria-label="Priority status">
            {priorityRow.map((entry) => {
              const label = entry.state === 'priority' ? `${entry.name}: has priority` : entry.state === 'passed' ? `${entry.name}: passed` : `${entry.name}: waiting`;
              const short = entry.name.slice(0, 1).toUpperCase();
              return (
                <li
                  key={entry.id}
                  className={[
                    styles.priorityChip,
                    entry.state === 'priority' ? styles.priorityActive : entry.state === 'passed' ? styles.priorityPassed : styles.priorityWaiting,
                  ].join(' ')}
                  title={label}
                  aria-label={label}
                  data-priority-state={entry.state}
                >
                  {entry.state === 'passed' ? <Check size={11} strokeWidth={3} aria-hidden="true" /> : <span aria-hidden="true">{short}</span>}
                </li>
              );
            })}
          </ul>
        )}
      </div>
      <ol className={styles.list}>
        {groups.map((group, index) => (
          <StackItem
            key={keys[index]}
            item={group.lead}
            count={group.count}
            index={index}
            total={groups.length}
            clickable={clickable.has(group.lead.id!)}
            selected={selected.has(group.lead.id!)}
            sleeve={sleeveOf(group.lead)}
            onClick={onClick}
            origin={originOf(group.lead)}
          />
        ))}
      </ol>
    </section>
  );
}

function StackItem({ item, count, index, total, clickable, selected, sleeve, onClick, origin }: {
  item: CardView;
  count: number;
  index: number;
  total: number;
  clickable: boolean;
  selected: boolean;
  sleeve: string;
  onClick(id: string): void;
  origin: string | undefined;
}) {
  const ref = useRef<HTMLLIElement>(null);
  const fxMode = useCardStyleFxMode();
  const setZoom = useMatchUi((state) => state.setZoom);
  const setSourceHover = useMatchUi((state) => state.setSourceHover);
  const setHoveredStackId = useMatchUi((state) => state.setHoveredStackId);
  const ability = isStackAbility(item) ? item : null;
  const face = ability?.sourceCard ?? item;
  useFlip(ability ? item.id : (item.cardId ?? item.id), ref, { fallbackOrigin: origin });

  return (
    <li
      ref={ref}
      className={[styles.item, index === 0 ? styles.top : '', count > 1 ? styles.grouped : '', clickable ? styles.clickable : '', selected ? styles.selected : ''].join(' ')}
      style={{ zIndex: total - index, ['--i' as string]: index }}
      onPointerEnter={(event) => {
        setZoom({ card: item, x: event.clientX, y: event.clientY, sleeve });
        // an ability marks the permanent it comes from: which of two Guiding Hydras it belongs to (#227)
        setSourceHover(stackSourceId(item));
        setHoveredStackId(item.id ?? null);
      }}
      onPointerLeave={() => {
        setZoom(null);
        setSourceHover(null);
        setHoveredStackId(null);
      }}
      onClick={() => clickable && onClick(item.id!)}
      role={clickable ? 'button' : undefined}
      tabIndex={clickable ? 0 : -1}
      onMouseDown={preventMatchObjectMouseFocus}
      onKeyDown={(event) => {
        if (clickable && isMatchObjectKey(event.nativeEvent)) {
          event.preventDefault();
          onClick(item.id!);
        }
      }}
      data-object-id={item.id}
      data-grouped={count > 1 ? '' : undefined}
      aria-label={`${ability ? 'Ability of ' : ''}${face.name}${count > 1 ? `, ${count} copies` : ''}${index === 0 ? ', resolves next' : ''}`}
    >
      {ability ? <AbilityCard ability={item} sleeve={sleeve} /> : <CardFace card={face} sleeve={sleeve} size="normal" entering={fxMode !== 'still'} />}
      {index === 0 && <span className={styles.next}>Resolving next</span>}
      {count > 1 && <span className={styles.batchCount} data-stack-count={count} aria-hidden="true">×{count}</span>}
    </li>
  );
}
