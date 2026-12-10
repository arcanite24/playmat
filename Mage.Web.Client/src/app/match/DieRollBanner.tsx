import { Dices, X } from 'lucide-react';
import { useEffect, useState } from 'react';
import { formatPlanarResult } from '../../core/game/dieRoll';
import { useSession } from '../stores/session';
import { useSettings } from '../stores/settings';
import { motionAllowed } from './flip';
import { useMatchUi } from './matchUi';
import styles from './MatchStage.module.css';

const ROLL_DURATION_MS = 520;
const ROLL_TICK_MS = 55;
const DISMISS_MS = 4800;

/**
 * Animated die-roll toast/banner at the top of the table (#486): shows the die tumbling briefly (when animations
 * are enabled) and lands on the rolled result with the player and source card (e.g. Hoarding Ogre).
 */
export function DieRollBanner() {
  const active = useMatchUi((state) => state.dieRoll);
  const setDieRoll = useMatchUi((state) => state.setDieRoll);
  const setZoom = useMatchUi((state) => state.setZoom);
  const myName = useSession((state) => state.userName);
  const animations = useSettings((state) => state.settings.animations);
  const [rollingFace, setRollingFace] = useState<{ key: number; label: string } | null>(null);

  useEffect(() => {
    if (!active) return;
    const { key, roll } = active;
    const animate = animations && motionAllowed();
    let tickTimer: number | null = null;
    let settleTimer: number | null = null;
    if (animate) {
      const sample = () => {
        if (roll.kind === 'planar') {
          const faces = ['Chaos', 'Planeswalk', 'Blank'];
          return faces[Math.floor(Math.random() * faces.length)];
        }
        return String(Math.floor(Math.random() * roll.sides) + 1);
      };
      setRollingFace({ key, label: sample() });
      tickTimer = window.setInterval(() => {
        setRollingFace({ key, label: sample() });
      }, ROLL_TICK_MS);
      settleTimer = window.setTimeout(() => {
        if (tickTimer) window.clearInterval(tickTimer);
        tickTimer = null;
        setRollingFace(null);
      }, ROLL_DURATION_MS);
    }
    const hideTimer = window.setTimeout(() => {
      setDieRoll(null);
    }, DISMISS_MS);
    return () => {
      if (tickTimer) window.clearInterval(tickTimer);
      if (settleTimer) window.clearTimeout(settleTimer);
      window.clearTimeout(hideTimer);
    };
  }, [active, animations, setDieRoll]);

  if (!active) return null;
  const { key, roll, sourceCard } = active;
  const rolling = rollingFace?.key === key;
  const who = roll.player === 'You' || (!!myName && roll.player === myName) ? 'You' : roll.player;
  const finalLabel = roll.kind === 'planar' ? formatPlanarResult(roll.result) : roll.results.join(', ');
  const shown = rolling ? rollingFace.label : finalLabel;
  const dieLabel = roll.kind === 'planar' ? 'Planar' : `${roll.count > 1 ? roll.count : ''}d${roll.sides}`;

  return (
    <aside className={styles.dieBanner} role="status" aria-live="polite" aria-label={`Die roll: ${who} rolled ${finalLabel}`}>
      <span className={[styles.dieFace, rolling ? styles.dieFaceRolling : styles.dieFaceSettled].join(' ')} aria-hidden="true">
        <span className={styles.dieKind}>{dieLabel}</span>
        <b className={styles.dieValue}>{shown}</b>
      </span>
      <div className={styles.dieBody}>
        <div className={styles.dieHeadline}>
          <Dices size={14} aria-hidden="true" />
          <span>
            <b>{who}</b> rolled {roll.kind === 'planar' ? 'a planar die' : `${roll.count > 1 ? roll.count : 'a '}d${roll.sides}`}
          </span>
        </div>
        {!rolling && roll.kind === 'numerical' && roll.ignored.length > 0 && (
          <span className={styles.dieIgnored}>Ignored {roll.ignored.join(', ')}</span>
        )}
        {roll.sourceName && (
          sourceCard ? (
            <button
              type="button"
              className={styles.dieSourceButton}
              onPointerEnter={(event) => {
                if (event.pointerType !== 'touch') {
                  setZoom({ card: sourceCard, x: event.clientX, y: event.clientY, anchor: event.currentTarget });
                }
              }}
              onPointerLeave={() => setZoom(null)}
            >
              {roll.sourceName}
            </button>
          ) : (
            <span className={styles.dieSource}>{roll.sourceName}</span>
          )
        )}
      </div>
      <button type="button" className={styles.dieClose} aria-label="Dismiss die roll" onClick={() => setDieRoll(null)}>
        <X size={15} aria-hidden="true" />
      </button>
    </aside>
  );
}
