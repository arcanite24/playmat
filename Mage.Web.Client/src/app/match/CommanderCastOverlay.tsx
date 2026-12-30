import { Crown } from 'lucide-react';
import { useEffect, useRef, useState, type CSSProperties } from 'react';
import type { GameView, PlayerLook, PlayerView } from '../../protocol/generated/views';
import { useSettings } from '../stores/settings';
import { CardFace } from '../ui/CardFace';
import { detectCommanderCasts, type CommanderCastEvent } from './commanderCast';
import { lastPlacement, motionAllowed } from './flip';
import { useObjectCenter, useStage } from './stageContext';
import styles from './CommanderCastOverlay.module.css';

const CAST_DURATION_MS = 1850;

const EMBERS = Array.from({ length: 16 }, (_, index) => {
  const angle = (index / 16) * Math.PI * 2 + (index % 2) * 0.19;
  const dist = 128 + ((index * 37) % 92);
  return {
    dx: Math.round(Math.cos(angle) * dist),
    dy: Math.round(Math.sin(angle) * dist),
    delay: 110 + (index % 5) * 45,
  };
});

const RAYS = Array.from({ length: 8 }, (_, index) => index * 45);
const TICKS = Array.from({ length: 12 }, (_, index) => index * 30);

const vars = (values: Record<string, string | number>) => values as CSSProperties;

interface ActiveCast {
  event: CommanderCastEvent;
  streak: { x: number; y: number; length: number; angle: number } | null;
}

/**
 * Watches game views for newly cast commander spells and plays a heroic non-blocking entrance reveal
 * over the center of the table. Back-to-back casts queue cleanly instead of overlapping.
 */
export function CommanderCastOverlay({
  view,
  myPlayerId,
  lookOf,
}: {
  view: GameView | null;
  myPlayerId: string | null;
  lookOf?: (player: PlayerView | undefined) => PlayerLook | undefined;
}) {
  const cardEffects = useSettings((state) => state.settings.cardEffects);
  const center = useObjectCenter();
  const stage = useStage();
  const previousView = useRef<GameView | null>(null);
  const queue = useRef<ActiveCast[]>([]);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [active, setActive] = useState<ActiveCast | null>(null);
  const activeRef = useRef(false);

  const playNext = useRef(() => {
    const next = queue.current.shift() ?? null;
    if (!next) {
      activeRef.current = false;
      setActive(null);
      return;
    }
    activeRef.current = true;
    setActive(next);
    timer.current = setTimeout(() => {
      timer.current = null;
      playNext.current();
    }, CAST_DURATION_MS);
  });

  useEffect(() => () => {
    if (timer.current) clearTimeout(timer.current);
  }, []);

  useEffect(() => {
    if (!view) return;
    const prev = previousView.current;
    previousView.current = view;
    if (!prev || cardEffects === 'off') return;

    const frameForPlayer = (playerId: string) => {
      const player = (view.players ?? []).find((p) => p.playerId === playerId);
      return lookOf ? lookOf(player)?.commandFrame ?? null : null;
    };

    const casts = detectCommanderCasts(prev, view, myPlayerId, frameForPlayer);
    if (casts.length === 0) return;

    const cx = stage.width / 2;
    const cy = stage.height / 2;

    for (const event of casts) {
      let streak: ActiveCast['streak'] = null;
      if (motionAllowed()) {
        const prevOrigin = center(event.cardId) ?? (() => {
          const placed = lastPlacement(event.cardId);
          return placed ? { x: placed.x + placed.width / 2, y: placed.y + placed.height / 2 } : null;
        })();
        if (prevOrigin && Math.hypot(cx - prevOrigin.x, cy - prevOrigin.y) > 90) {
          streak = {
            x: prevOrigin.x,
            y: prevOrigin.y,
            length: Math.hypot(cx - prevOrigin.x, cy - prevOrigin.y),
            angle: (Math.atan2(cy - prevOrigin.y, cx - prevOrigin.x) * 180) / Math.PI,
          };
        }
      }
      queue.current.push({ event, streak });
    }

    if (!activeRef.current) {
      playNext.current();
    }
  }, [view, myPlayerId, lookOf, cardEffects, center, stage.width, stage.height]);

  if (!active) return null;
  return <CommanderCastStage event={active.event} streak={active.streak} />;
}

/**
 * Pure presentational Commander Cast reveal stage (used by CommanderCastOverlay and /dev/vfx).
 */
export function CommanderCastStage({
  event,
  streak = null,
  hold = false,
}: {
  event: CommanderCastEvent;
  streak?: { x: number; y: number; length: number; angle: number } | null;
  hold?: boolean;
}) {
  const { palette, card, name, casterName, isMe, casts, tax } = event;
  const returning = casts > 1;
  const kicker = returning
    ? tax > 0
      ? `Commander returns · Cast #${casts} (+${tax} tax)`
      : `Commander returns · Cast #${casts}`
    : 'Commander cast';
  const sub = isMe ? 'You summon' : `${casterName} summons`;
  const hasPt = card.power !== undefined && card.toughness !== undefined && String(card.power) !== '';

  return (
    <div
      className={[styles.overlay, hold ? styles.hold : ''].join(' ')}
      style={vars({
        '--cmd-primary': palette.primary,
        '--cmd-secondary': palette.secondary,
        '--cmd-hot': palette.hot,
        '--cmd-deep': palette.deep,
      })}
      data-testid="commander-cast-overlay"
      aria-hidden="true"
    >
      <div className={styles.vignette} />

      {streak && (
        <span
          className={styles.streak}
          style={vars({
            left: streak.x,
            top: streak.y,
            width: streak.length,
            rotate: `${streak.angle}deg`,
          })}
        />
      )}

      <div className={styles.center}>
        <div className={styles.emblem}>
          <div className={styles.rays}>
            {RAYS.map((angle) => (
              <span key={angle} className={styles.ray} style={vars({ '--turn': `${angle}deg` })} />
            ))}
          </div>

          <svg className={styles.ringOuter} viewBox="-120 -120 240 240">
            <circle r="108" className={styles.astrolabeMain} />
            <circle r="96" className={styles.astrolabeDash} />
            {TICKS.map((angle) => {
              const rad = (angle * Math.PI) / 180;
              const x1 = Math.cos(rad) * 101;
              const y1 = Math.sin(rad) * 101;
              const x2 = Math.cos(rad) * 116;
              const y2 = Math.sin(rad) * 116;
              return <line key={angle} x1={x1} y1={y1} x2={x2} y2={y2} className={styles.astrolabeTick} />;
            })}
          </svg>

          <svg className={styles.ringInner} viewBox="-100 -100 200 200">
            <circle r="84" className={styles.astrolabeDash} />
            <circle r="72" className={styles.astrolabeMain} />
            {[0, 90, 180, 270].map((angle) => {
              const rad = (angle * Math.PI) / 180;
              const x = Math.cos(rad) * 72;
              const y = Math.sin(rad) * 72;
              return <polygon key={angle} points={`${x},${y - 5} ${x + 5},${y} ${x},${y + 5} ${x - 5},${y}`} className={styles.astrolabeDiamond} />;
            })}
          </svg>

          <span className={styles.shockRing} />

          {EMBERS.map((ember, index) => (
            <span
              key={index}
              className={styles.ember}
              style={vars({
                '--dx': `${ember.dx}px`,
                '--dy': `${ember.dy}px`,
                '--delay': `${ember.delay}ms`,
              })}
            />
          ))}

          <div className={styles.cardShell}>
            <div className={styles.cardFrame}>
              <CardFace card={card} size="normal" priority="eager" />
            </div>
            <span className={styles.sheen} />
          </div>
        </div>

        <div className={styles.banner}>
          <div className={styles.bannerRule}>
            <span className={styles.ruleLine} />
            <Crown size={14} aria-hidden="true" />
            <span>{kicker}</span>
            <span className={styles.ruleLine} />
          </div>
          <h2 className={styles.cmdName}>{name}</h2>
          <div className={styles.cmdMeta}>
            <span>{sub}</span>
            {hasPt && <span className={styles.ptChip}>{card.power}/{card.toughness}</span>}
          </div>
        </div>
      </div>
    </div>
  );
}
