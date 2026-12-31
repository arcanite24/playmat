import { CalendarDays, Swords } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { Navigate, useLocation } from 'react-router-dom';
import type { CareerChallenge } from '../../protocol/generated/views';
import { api } from '../connection';
import { toWire } from '../decks/deckModel';
import { registerMessages, useT } from '../i18n';
import messages from '../i18n/en/career';
import { useDecks } from '../stores/decks';
import { usePlay } from '../stores/play';
import { useDeckRoster } from '../stores/useDeckRoster';
import { Button } from '../ui/Button';
import { useCareerState } from './careerData';
import { playMode, useChallenge, useMetaLibrary } from './careerModesData';
import { twistLines } from './careerModesModel';
import { challengeBoardMode, challengeRuleKey, constructedFormats } from './ladderModel';
import { ScoreBoard } from './ScoreBoard';
import { useSceneArt } from './careerScene';
import { PortraitCard } from './Portraits';
import { Versus } from './Versus';
import { LineList, ModeResult } from './ModeParts';
import styles from './CareerModes.module.css';

registerMessages(messages);

/** The weekly challenge: play the fixed deck for the leaderboard, or bring any personal or meta deck unranked. */
export function CareerChallengeScreen() {
  const t = useT();
  const state = useCareerState();
  const enabled = state.data?.enabled === true;
  const challenge = useChallenge(enabled);

  if (state.isPending) return <p className={styles.note}>{t('career.loading')}</p>;
  if (!enabled) return <Navigate to="/" replace />;
  return (
    <div className={styles.page}>
      <div className={styles.scroll}>
        <ModeResult kind="challenge" />
        {challenge.isPending && <p className={styles.note}>{t('career.loading')}</p>}
        {challenge.isError && <p className={styles.error} role="alert">{t('career.failed')}</p>}
        {challenge.data && <Challenge challenge={challenge.data} />}
      </div>
    </div>
  );
}

function Challenge({ challenge }: { challenge: CareerChallenge }) {
  const t = useT();
  const location = useLocation();
  const playing = usePlay((play) => play.phase !== 'idle');
  const meta = useMetaLibrary(true);
  const roster = useDeckRoster();
  const loaded = useDecks((d) => d.loaded);
  const refresh = useDecks((d) => d.refresh);
  const loadList = useDecks((d) => d.loadList);
  const [selection, setSelection] = useState('fixed');
  const [versus, setVersus] = useState(false);

  useEffect(() => {
    if (!loaded) void refresh();
  }, [loaded, refresh]);

  const formats = useMemo(() => {
    const base = constructedFormats(meta.data);
    const cmdr = (meta.data ?? []).find((f) => f.id === 'commander');
    if (cmdr && cmdr.decks && cmdr.decks.length > 0 && !base.some((f) => f.id === 'commander')) {
      return [...base, { id: cmdr.id ?? 'commander', name: cmdr.name ?? 'Commander', decks: cmdr.decks }];
    }
    return base;
  }, [meta.data]);
  const personalDecks = useMemo(() => roster.filter((d) => d.cardCount >= 40), [roster]);
  const isFixed = selection === 'fixed';
  const pickedPersonal = selection.startsWith('deck:') ? personalDecks.find((d) => `deck:${d.id}` === selection) : null;
  const pickedMeta = selection.startsWith('meta:')
    ? formats.flatMap((format) => format.decks).find((deck) => `meta:${deck.file}` === selection)
    : null;
  const chosenDeckName = isFixed
    ? (challenge.name ?? '')
    : (pickedPersonal?.name ?? pickedMeta?.name ?? '');
  const chosenDeckColors = isFixed
    ? undefined
    : pickedPersonal
      ? pickedPersonal.colors.join('')
      : pickedMeta?.colors;

  const twists = twistLines(challenge.twists);
  const rule = t(challengeRuleKey(challenge.rule));
  useSceneArt(challenge.cover);

  return (
    <>
      <header className={styles.modeHead}>
        <div>
          <p className={styles.kicker}><CalendarDays size={16} aria-hidden="true" /> {t('career.challenge.week', { week: challenge.week ?? '' })}</p>
          <h1 className={styles.modeTitle}>{challenge.name}</h1>
          <p className={styles.lead}>{challenge.text}</p>
        </div>
      </header>
      <div className={styles.split}>
        <article className={styles.detail} aria-labelledby="challenge-opponent">
          <div className={styles.detailArt}>
            <PortraitCard name={challenge.opponentName ?? ''} cover={challenge.cover} boss size="sm" />
          </div>
          <div className={styles.detailBody}>
            <header className={styles.detailHead}>
              <h2 id="challenge-opponent">{challenge.opponentName}</h2>
            </header>
            <p className={styles.small}>
              {t('career.node.skill', { skill: challenge.skill ?? 1 })} · {t(isFixed ? 'career.challenge.fixed' : 'career.challenge.freeDeckNote')}
              {challenge.format ? ` · ${t('career.challenge.format', { format: challenge.format })}` : ''}
              {challenge.planeChase ? ` · ${t('career.planechase.active')}` : ''}
            </p>
            <p className={styles.rule}>{rule}</p>
            {twists.length > 0 && (
              <>
                <h3 className={styles.subhead}>{t('career.twist.title')}</h3>
                <LineList lines={twists} className={styles.twists} />
              </>
            )}
            <label className={styles.field}>
              <span>{t('career.horde.deck')}</span>
              <select value={selection} onChange={(event) => setSelection(event.target.value)}>
                <option value="fixed">{t('career.challenge.fixedDeckOption')}</option>
                {personalDecks.length > 0 && (
                  <optgroup label={t('career.horde.yourDecks')}>
                    {personalDecks.map((deck) => <option key={deck.id} value={`deck:${deck.id}`}>{deck.name}</option>)}
                  </optgroup>
                )}
                {formats.map((format) => (
                  <optgroup key={format.id} label={format.name}>
                    {format.decks.map((deck) => <option key={deck.file} value={`meta:${deck.file}`}>{deck.name}</option>)}
                  </optgroup>
                ))}
              </select>
            </label>
            <h3 className={styles.subhead}>{t('career.challenge.yours')}</h3>
            <p className={styles.small}>
              {(challenge.attempts ?? 0) === 0
                ? t('career.challenge.notYet')
                : challenge.won
                  ? t('career.challenge.best', { turns: challenge.bestTurns ?? 0, life: challenge.bestLife ?? 0, count: challenge.attempts ?? 0 })
                  : t('career.challenge.noWin', { count: challenge.attempts ?? 0 })}
            </p>
            <div className={styles.actions}>
              <Button variant="decision" size="lg" icon={<Swords size={18} />} disabled={playing} onClick={() => setVersus(true)} data-nav>
                {t((challenge.attempts ?? 0) > 0 ? 'career.challenge.again' : 'career.challenge.play')}
              </Button>
            </div>
          </div>
        </article>
        <ScoreBoard mode={challengeBoardMode(challenge.boardMode)} board={challenge.week ?? ''} title={t('career.challenge.board')} />
      </div>
      {versus && (
        <Versus
          kicker={t('career.challenge.week', { week: challenge.week ?? '' })}
          opponent={{ name: challenge.opponentName ?? '', cover: challenge.cover, boss: true }}
          deck={{ name: chosenDeckName, colors: chosenDeckColors }}
          stakes={[
            t(isFixed ? 'career.challenge.fixed' : 'career.challenge.freeDeckNote'),
            ...(challenge.planeChase ? [t('career.planechase.active')] : []),
            ...twists.map((line) => t(line.key, line.vars)),
            rule,
          ]}
          onFight={() => playMode('challenge', async () => {
            if (isFixed) return api.careerChallengePlay();
            if (pickedPersonal) {
              const list = await loadList(pickedPersonal.id);
              return api.careerChallengePlay(null, toWire(list) as never);
            }
            return api.careerChallengePlay(pickedMeta?.file ?? '', null);
          }, null, { back: location.pathname })}
          onClose={() => setVersus(false)}
        />
      )}
    </>
  );
}
