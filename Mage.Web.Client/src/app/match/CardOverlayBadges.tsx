import type { EffectiveManaCost, StatOverlay } from '../../core/game/cardStats';
import { ManaCost } from '../ui/ManaCost';
import styles from './CardOverlayBadges.module.css';

/**
 * Arena-style computed mana cost and live P/T overlays rendered inside a CardFace's `overlay` slot.
 * Kept in the lazy match chunk so the entry bundle stays lean.
 */
export function CardOverlayBadges({
  cost,
  stats,
}: {
  cost?: EffectiveManaCost | null;
  stats?: StatOverlay | null;
}) {
  if (!cost && !stats) return null;
  return (
    <>
      {cost && (
        <span className={styles.costBadge} data-cost={cost.change} data-modified-cost={cost.change} aria-hidden="true">
          <ManaCost cost={cost.symbols} size="sm" />
        </span>
      )}
      {stats && (
        <span
          className={styles.statBadge}
          data-tone={stats.damaged || stats.powerTone === 'down' || stats.toughnessTone === 'down'
            ? 'down'
            : stats.powerTone === 'up' || stats.toughnessTone === 'up'
              ? 'up'
              : undefined}
          aria-hidden="true"
        >
          <span className={styles[`stat_${stats.powerTone}`]}>{stats.power}</span>
          <span className={styles.statSep}>/</span>
          <span className={styles[`stat_${stats.toughnessTone}`]}>{stats.toughness}</span>
        </span>
      )}
    </>
  );
}
