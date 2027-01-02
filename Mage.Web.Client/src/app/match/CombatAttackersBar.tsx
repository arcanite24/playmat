import { ChevronDown, ChevronUp, Shield, Swords } from 'lucide-react';
import { useMemo, useState } from 'react';
import { keywordMarks } from '../../core/game/keywords';
import type { Interaction } from '../../core/game/interaction';
import type { CardView, GameView } from '../../protocol/generated/views';
import { useT } from '../i18n';
import { CardFace } from '../ui/CardFace';
import './matchMessages';
import { useMatchUi } from './matchUi';
import styles from './CombatAttackersBar.module.css';

export interface AttackingEntry {
  id: string;
  card: CardView;
  name: string;
  pt: string | null;
  keywords: string[];
  menace: boolean;
  defenderName: string | null;
  defendingMe: boolean;
  blockerNames: string[];
}

/** True when the server is asking which attacker a selected blocker should block. */
function isBlockTargetPrompt(interaction: Pick<Interaction, 'mode' | 'prompt'>): boolean {
  return interaction.mode === 'target' && /attacker to block/i.test(interaction.prompt?.text ?? '');
}

/**
 * Extracts attacking creatures from `view.combat` for the dedicated Combat Attackers strip.
 * When `choosingTarget` is true, prioritizes/includes every attacker that is currently clickable
 * so crowded 4-player Commander boards always expose large, unambiguous blocker targets.
 */
function combatAttackers(
  view: GameView | null | undefined,
  myId: string | null | undefined,
  clickable: ReadonlySet<string>,
  choosingTarget: boolean,
): AttackingEntry[] {
  const groups = view?.combat ?? [];
  if (groups.length === 0) return [];
  const multiOpponent = (view?.players?.length ?? 0) > 2;
  const myPlayer = myId ? (view?.players ?? []).find((player) => player.playerId === myId) : undefined;
  const myPermanentIds = new Set(Object.keys(myPlayer?.battlefield ?? {}));
  const entries: AttackingEntry[] = [];
  for (const group of groups) {
    const defenderId = group.defenderId;
    const defendingMyPlayer = Boolean(myId && defenderId === myId);
    const defendingMe = Boolean(myId && (defendingMyPlayer || (defenderId && myPermanentIds.has(defenderId))));
    const defenderName = multiOpponent && group.defenderName
      ? (defendingMyPlayer ? 'You' : group.defenderName)
      : null;
    const blockerNames = Object.values(group.blockers ?? {}).map((blocker) => blocker.name || blocker.displayName || 'Blocker');
    for (const [key, card] of Object.entries(group.attackers ?? {})) {
      const id = card.id ?? key;
      if (!id) continue;
      if (choosingTarget && clickable.size > 0 && !clickable.has(id) && !defendingMe) continue;
      const marks = keywordMarks(card).map((mark) => mark.name);
      const hasPt = card.power !== undefined && card.toughness !== undefined && card.power !== '' && card.toughness !== '';
      entries.push({
        id,
        card,
        name: card.name || card.displayName || (card.faceDown ? 'Face-down creature' : 'Attacker'),
        pt: hasPt ? `${card.power}/${card.toughness}` : null,
        keywords: marks,
        menace: marks.includes('Menace'),
        defenderName,
        defendingMe,
        blockerNames,
      });
    }
  }
  if (!choosingTarget && multiOpponent && myId) {
    const mine = entries.filter((entry) => entry.defendingMe);
    if (mine.length > 0) return mine;
  }
  return entries;
}

/**
 * Dedicated side-by-side Combat Attackers strip shown during blocker declaration and blocker-target
 * assignment. Especially helpful in 4-player Commander where attackers across opponent lanes can
 * be small or crowded.
 */
export function CombatAttackersBar({
  view,
  myId,
  interaction,
  clickable,
  blockerName,
  sleeveOf,
  onPick,
}: {
  view: GameView | null | undefined;
  myId: string | null | undefined;
  interaction: Interaction;
  clickable: ReadonlySet<string>;
  blockerName?: string | null;
  sleeveOf?: (card: CardView) => string;
  onPick(id: string): void;
}) {
  const t = useT();
  const setZoom = useMatchUi((state) => state.setZoom);
  const choosingTarget = isBlockTargetPrompt(interaction);
  const active = interaction.mode === 'declareBlockers' || choosingTarget;
  const [collapsedAt, setCollapsedAt] = useState<string | null>(null);
  const collapseKey = `${view?.turn ?? 0}:${choosingTarget ? 'pick' : 'block'}`;
  const collapsed = active && !choosingTarget && collapsedAt === collapseKey;

  const entries = useMemo(
    () => (active ? combatAttackers(view, myId, clickable, choosingTarget) : []),
    [active, view, myId, clickable, choosingTarget],
  );

  if (!active || entries.length === 0) return null;

  const heading = choosingTarget
    ? (blockerName
      ? t('match.blockStrip.assignNamed', { name: blockerName })
      : t('match.blockStrip.assign'))
    : t('match.blockStrip.title', { count: entries.length });

  return (
    <section
      className={[
        styles.strip,
        choosingTarget ? styles.stripChoosing : '',
        collapsed ? styles.stripCollapsed : '',
      ].join(' ')}
      aria-label={heading}
      data-pad
    >
      <div className={styles.head}>
        <h3 className={[styles.title, choosingTarget ? styles.titleChoosing : ''].join(' ')}>
          <Swords size={16} aria-hidden="true" />
          <span>{heading}</span>
        </h3>
        {!collapsed && (
          <span className={styles.hint}>
            {t(choosingTarget ? 'match.blockStrip.pickHint' : 'match.blockStrip.selectBlockerHint')}
          </span>
        )}
        {!choosingTarget && (
          <button
            type="button"
            className={styles.toggle}
            aria-expanded={!collapsed}
            aria-label={t(collapsed ? 'match.blockStrip.expand' : 'match.blockStrip.collapse')}
            onClick={() => setCollapsedAt((current) => (current === collapseKey ? null : collapseKey))}
          >
            {collapsed ? <ChevronUp size={15} aria-hidden="true" /> : <ChevronDown size={15} aria-hidden="true" />}
            <span>{collapsed ? t('match.blockStrip.show') : t('match.blockStrip.hide')}</span>
          </button>
        )}
      </div>

      {!collapsed && (
        <ul className={styles.list}>
          {entries.map((entry) => {
            const isTarget = choosingTarget && clickable.has(entry.id);
            const blocked = entry.blockerNames.length > 0;
            const menaceShort = entry.menace && entry.blockerNames.length === 1;
            const blockerSummary = menaceShort
              ? t('match.blockStrip.menaceOne', { names: entry.blockerNames.join(', ') })
              : blocked
                ? t('match.blockStrip.blockedBy', { names: entry.blockerNames.join(', ') })
                : t('match.blockStrip.unblocked');
            const content = (
              <>
                <span className={styles.art} aria-hidden="true">
                  <CardFace card={entry.card} sleeve={sleeveOf?.(entry.card)} size="small" />
                </span>
                <span className={styles.body}>
                  <span className={styles.nameRow}>
                    <span className={styles.name} title={entry.name}>{entry.name}</span>
                    {entry.pt && <span className={styles.pt}>{entry.pt}</span>}
                  </span>
                  {entry.defenderName && (
                    <span className={styles.targetTag}>{t('match.blockStrip.attacking', { name: entry.defenderName })}</span>
                  )}
                  {entry.keywords.length > 0 && (
                    <span className={styles.keywords}>
                      {entry.keywords.slice(0, 4).map((keyword) => (
                        <span key={keyword} className={styles.keyword}>{keyword}</span>
                      ))}
                      {entry.keywords.length > 4 && (
                        <span className={styles.keyword}>+{entry.keywords.length - 4}</span>
                      )}
                    </span>
                  )}
                  <span
                    className={[
                      styles.blockers,
                      menaceShort ? styles.blockersWarn : blocked ? styles.blockersOk : '',
                    ].join(' ')}
                  >
                    <Shield size={13} aria-hidden="true" />
                    <span>{blockerSummary}</span>
                  </span>
                </span>
              </>
            );
            const ariaLabel = [
              entry.name,
              entry.pt,
              entry.keywords.join(', '),
              blockerSummary,
              isTarget ? t('match.blockStrip.blockThis') : '',
            ].filter(Boolean).join('. ');

            return (
              <li key={entry.id} className={styles.item}>
                {choosingTarget ? (
                  <button
                    type="button"
                    className={[
                      styles.cardButton,
                      isTarget ? styles.cardTarget : styles.cardDisabled,
                      blocked && !isTarget ? styles.cardBlocked : '',
                    ].join(' ')}
                    disabled={!isTarget}
                    data-attacker-strip-id={entry.id}
                    aria-label={ariaLabel}
                    onClick={() => onPick(entry.id)}
                    onPointerEnter={(event) => {
                      if (event.pointerType !== 'touch') {
                        setZoom({ card: entry.card, x: event.clientX, y: event.clientY, sleeve: sleeveOf?.(entry.card), anchor: event.currentTarget });
                      }
                    }}
                    onPointerLeave={() => setZoom(null)}
                  >
                    {content}
                  </button>
                ) : (
                  <article
                    className={[
                      styles.card,
                      blocked ? styles.cardBlocked : '',
                    ].join(' ')}
                    data-attacker-strip-id={entry.id}
                    aria-label={ariaLabel}
                    onPointerEnter={(event) => {
                      if (event.pointerType !== 'touch') {
                        setZoom({ card: entry.card, x: event.clientX, y: event.clientY, sleeve: sleeveOf?.(entry.card), anchor: event.currentTarget });
                      }
                    }}
                    onPointerLeave={() => setZoom(null)}
                  >
                    {content}
                  </article>
                )}
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
