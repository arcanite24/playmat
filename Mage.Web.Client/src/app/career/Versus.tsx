import { ArrowLeft, Crown, EyeOff, Swords } from 'lucide-react';
import { useEffect, useRef, useState, type CSSProperties } from 'react';
import { createPortal } from 'react-dom';
import { useT } from '../i18n';
import { useSession } from '../stores/session';
import { Button } from '../ui/Button';
import { CareerAvatar } from './CareerScreen';
import { useCareerLook } from './careerData';
import { ART_COLORS, artColors } from './careerModesModel';
import { playCareerCue } from './careerSound';
import { Crest } from './ModeArt';
import { useStill } from './motion';
import { CardArt, Pips, type ArtCard } from './Portraits';
import styles from './Versus.module.css';

/** Who the player faces, as the versus screen shows them. */
export interface VersusOpponent {
  name: string;
  avatar?: string | null;
  tagline?: string;
  /** origin or role badge shown near the opponent name (e.g. Challenger, Community Ghost, Pilot) */
  badge?: string;
  colors?: string;
  cover?: ArtCard | null;
  boss?: boolean;
  /** what they say before the game */
  line?: string;
  /** the opponent's deck list and colors are hidden (Ranked / League) */
  deckHidden?: boolean;
  /** player's head-to-head record against this opponent */
  record?: { won: number; lost: number };
}

function stagePalette(name: string, colors: string | undefined, hidden: boolean | undefined, side: 'you' | 'them'): { light: string; dark: string } {
  if (hidden) {
    return side === 'you'
      ? { light: '#6fbb7c', dark: '#13261d' }
      : { light: '#6aa3e3', dark: '#122030' };
  }
  const picked = artColors(name, colors);
  return ART_COLORS[picked[0]] ?? ART_COLORS.C;
}

function VersusBackdrop({
  side,
  card,
  name,
  avatar,
  colors,
  boss,
  hidden,
}: {
  side: 'you' | 'them';
  card?: ArtCard | null;
  name: string;
  avatar?: string | null;
  colors?: string;
  boss?: boolean;
  hidden?: boolean;
}) {
  if (card?.name) {
    return <CardArt card={card} name={name} colors={colors} boss={boss} className={styles.sideArt} />;
  }
  const palette = stagePalette(name, colors, hidden, side);
  const style = {
    '--stage-light': palette.light,
    '--stage-dark': palette.dark,
  } as CSSProperties;
  return (
    <div className={[styles.stageBackdrop, side === 'them' ? styles.stageThem : styles.stageYou].join(' ')} style={style} aria-hidden="true">
      <div className={[styles.medallion, boss ? styles.medallionBoss : ''].join(' ')} data-medallion={side}>
        <div className={styles.medallionInner}>
          {avatar
            ? <CareerAvatar id={avatar} name={name} size={164} />
            : <Crest name={name} colors={hidden ? 'U' : colors} size={140} />}
        </div>
      </div>
    </div>
  );
}

/**
 * The beat before a Career game: you on the left, the opponent on the right, a forged brass seam and VS medallion
 * between you, stakes along a grounded command dock, and one decision to start. It stays up while the table is set.
 */
export function Versus({ opponent, deck, stakes, kicker, launching = false, statusText, onFight, onClose }: {
  opponent: VersusOpponent;
  deck: { name: string; art?: ArtCard | null; colors?: string };
  /** what the game pays or decides, one short line each */
  stakes: readonly string[];
  /** the mode or tier above the duel */
  kicker?: string;
  /** true when matchmaking already locked in the match and the table is starting automatically */
  launching?: boolean;
  /** status text shown in launching mode */
  statusText?: string;
  onFight?: () => Promise<void>;
  onClose(): void;
}) {
  const t = useT();
  const still = useStill();
  const user = useSession((session) => session.userName);
  const avatar = useCareerLook((look) => look.looks[user.toLowerCase()]?.avatar ?? null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const fight = useRef<HTMLButtonElement>(null);
  const activeBusy = launching || busy;

  useEffect(() => {
    playCareerCue('versus');
    if (!launching) fight.current?.focus();
  }, [launching]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && !activeBusy) {
        event.preventDefault();
        event.stopPropagation();
        onClose();
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [activeBusy, onClose]);

  async function start() {
    if (!onFight) return;
    setBusy(true);
    setError(null);
    playCareerCue('tap');
    try {
      await onFight();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
      setBusy(false);
    }
  }

  const yourHasArt = Boolean(deck.art?.name);
  const theirHasArt = Boolean(opponent.cover?.name);
  const hasTheirMeta = Boolean(opponent.colors || opponent.deckHidden || opponent.record);

  // on the body: the Career scene around it is animated, and a transformed parent would trap a fixed overlay
  return createPortal(
    <div
      className={[styles.versus, still ? styles.still : '', busy ? styles.busy : ''].join(' ')}
      role="dialog"
      aria-modal="true"
      aria-labelledby="versus-title"
    >
      <section className={styles.you}>
        <VersusBackdrop
          side="you"
          card={deck.art}
          name={deck.name}
          avatar={avatar}
          colors={deck.colors}
        />
        <div className={styles.scrimYou} aria-hidden="true" />
        <div className={styles.sideText}>
          <div className={styles.identityRow}>
            {yourHasArt && <CareerAvatar id={avatar} name={user} size={56} />}
            <div className={styles.identityCopy}>
              <b className={styles.sideName}>{user}</b>
              <small className={styles.sideNote}>{t('career.versus.with', { deck: deck.name })}</small>
              {deck.colors && (
                <div className={styles.metaRow}>
                  <Pips colors={deck.colors} />
                </div>
              )}
            </div>
          </div>
        </div>
      </section>

      <section className={styles.them}>
        <VersusBackdrop
          side="them"
          card={opponent.cover}
          name={opponent.name}
          avatar={opponent.avatar}
          colors={opponent.colors}
          boss={opponent.boss}
          hidden={opponent.deckHidden}
        />
        <div className={styles.scrimThem} aria-hidden="true" />
        <div className={styles.sideText}>
          {opponent.line && <q className={styles.line}>{opponent.line}</q>}
          <div className={[styles.identityRow, styles.identityRowRight].join(' ')}>
            <div className={styles.identityCopy}>
              <b className={styles.sideName}>{opponent.name}</b>
              {opponent.badge && <span className={styles.sideBadge}>{opponent.badge}</span>}
              {opponent.tagline && <small className={styles.sideNote}>{opponent.tagline}</small>}
              {hasTheirMeta && (
                <div className={[styles.metaRow, styles.metaRowRight].join(' ')}>
                  {opponent.colors && <Pips colors={opponent.colors} />}
                  {opponent.deckHidden && (
                    <span className={styles.metaTag}>
                      <EyeOff size={14} aria-hidden="true" />
                      {t('career.versus.hiddenDeck')}
                    </span>
                  )}
                  {opponent.record && (
                    <span className={styles.metaTag}>
                      {t('career.versus.h2h', opponent.record)}
                    </span>
                  )}
                </div>
              )}
            </div>
            {theirHasArt && opponent.avatar && <CareerAvatar id={opponent.avatar} name={opponent.name} size={56} />}
          </div>
        </div>
      </section>

      <svg className={styles.seam} viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
        <line x1="54" y1="0" x2="46" y2="100" className={styles.seamGlow} vectorEffect="non-scaling-stroke" />
        <line x1="54" y1="0" x2="46" y2="100" className={styles.seamCore} vectorEffect="non-scaling-stroke" />
        {busy && <line x1="54" y1="0" x2="46" y2="100" className={styles.seamPulse} vectorEffect="non-scaling-stroke" />}
      </svg>
      <span className={styles.seamH} aria-hidden="true" />

      {(kicker || opponent.boss) && (
        <header className={styles.topBar} data-boss={opponent.boss ? '' : undefined}>
          <span className={styles.topPlaque}>
            {opponent.boss && <Crown size={15} aria-hidden="true" />}
            <span>{kicker ?? t('career.versus.boss')}</span>
          </span>
        </header>
      )}

      <div className={[styles.vsWrap, opponent.boss ? styles.vsBoss : ''].join(' ')}>
        <div className={styles.vsDiamond} aria-hidden="true" />
        <h2 id="versus-title" className={styles.vs}>
          <span className={styles.srOnly}>{t('career.versus.title', { opponent: opponent.name })}</span>
          <span aria-hidden="true">{t('career.versus.vs')}</span>
        </h2>
      </div>

      <footer className={styles.dock}>
        {stakes.length > 0 && (
          <ul className={styles.stakes} aria-label={t('career.versus.stakes')}>
            {stakes.map((stake) => <li key={stake}>{stake}</li>)}
          </ul>
        )}
        {error && <p className={styles.error} role="alert">{t('career.playFailed')}: {error}</p>}
        <div className={styles.actions}>
          {launching ? (
            <Button variant="decision" size="xl" icon={<Swords size={22} />} busy disabled>
              {statusText ?? t('career.versus.setting')}
            </Button>
          ) : (
            <>
              <Button variant="quiet" icon={<ArrowLeft size={16} />} disabled={activeBusy} onClick={onClose}>{t('career.versus.back')}</Button>
              <Button ref={fight} variant="decision" size="xl" icon={<Swords size={22} />} busy={activeBusy} onClick={() => void start()}>
                {activeBusy ? t('career.versus.setting') : t('career.versus.fight')}
              </Button>
            </>
          )}
        </div>
      </footer>
    </div>,
    document.body,
  );
}
