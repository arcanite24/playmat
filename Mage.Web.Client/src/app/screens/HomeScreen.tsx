import { SlidersHorizontal } from 'lucide-react';
import { lazy, Suspense, useEffect, useMemo, useState, type CSSProperties } from 'react';
import { useNavigate } from 'react-router-dom';
import { META_PREFIX, RANDOM_META_PREFIX, sleeveFor, useDecks } from '../stores/decks';
import { useDeckRoster } from '../stores/useDeckRoster';
import { formatRules } from '../../core/decks/formats';
import { metaDecksFor } from '../../core/decks/metaDecks';
import { readJson, writeJson } from '../stores/persist';
import { useCoach } from '../stores/coach';
import { usePlay } from '../stores/play';
import { useT, type MessageKey } from '../i18n';
import { Button } from '../ui/Button';
import { DeckBox } from '../ui/DeckBox';
import { MatPrint } from '../ui/MatPrint';
import { deckPictures, storeCards, warmCards } from '../ui/imageCache';
import { useImportDrop, useImportPaste } from '../decks/import/useImportShortcuts';
import { openImport } from '../stores/importSheet';
import { aiDeckLabel, describeAi } from './aiSetup';
import { opponentSource } from '../solo/freePlay';
import { useCareerMessages } from '../solo/careerMessages';
import { slotsFull, useEmailStatus, useGameSlots, useServerInfo } from '../queries';
import styles from './HomeScreen.module.css';

// the banner and its code form load only for a player whose address still needs confirming
const EmailBanner = lazy(() => import('./EmailConfirm').then((module) => ({ default: module.EmailBanner })));
// the AI settings load the first time they are opened, out of the entry chunk (they bring the solo messages too)
const AiSettingsDialog = lazy(() => import('./AiSettingsDialog').then((module) => ({ default: module.AiSettingsDialog })));
// the widget board (#432): saved games, Today, ranks and the rest, as the player arranged them
const HomeBoard = lazy(() => import('../home/HomeBoard'));
// the month's server costs, on servers that take support

// Meta deck mode's format picker, out of the entry chunk
const MetaFormatPicker = lazy(() => import('./MetaFormatPicker'));

const SupportBar = lazy(() => import('../support/SupportBar').then((module) => ({ default: module.SupportBar })));

type Mode = 'ai' | 'meta' | 'practice' | 'friend' | 'ranked' | 'league' | 'challenges';
type Queue = 'ranked' | 'league' | 'challenges' | 'free' | 'friend';
type FreeMode = 'ai' | 'meta' | 'practice';

const RANKED_PATH = '/career/ranked';
const LEAGUE_PATH = '/career/league';
const CHALLENGES_PATH = '/challenges';

export const META_FORMAT_KEY = 'playmat.metaFormat';
export const META_DECK_KEY = 'playmat.metaDeck';
export const PLAY_MODE_KEY = 'playmat.playMode';
export const PLAY_FREE_MODE_KEY = 'playmat.playFreeMode';

const VALID_MODES: readonly Mode[] = ['ai', 'meta', 'practice', 'friend', 'ranked', 'league', 'challenges'];
const VALID_FREE_MODES: readonly FreeMode[] = ['ai', 'meta', 'practice'];

function readPlayMode(): Mode {
  const saved = readJson<unknown>(PLAY_MODE_KEY, null);
  return typeof saved === 'string' && (VALID_MODES as readonly string[]).includes(saved) ? (saved as Mode) : 'ai';
}

function readFreeMode(initialMode: Mode): FreeMode {
  if ((VALID_FREE_MODES as readonly string[]).includes(initialMode)) return initialMode as FreeMode;
  const saved = readJson<unknown>(PLAY_FREE_MODE_KEY, null);
  return typeof saved === 'string' && (VALID_FREE_MODES as readonly string[]).includes(saved) ? (saved as FreeMode) : 'ai';
}

// open tables and events have their own pages in the rail; here the only question is who you play: Ranked (on
// servers with Career), League, Solo Challenges, free play against the AI, or a friend
const QUEUES: { id: Queue; label: MessageKey }[] = [
  { id: 'ranked', label: 'home.queue.ranked' },
  { id: 'league', label: 'home.queue.league' },
  { id: 'challenges', label: 'home.queue.challenges' },
  { id: 'free', label: 'home.queue.free' },
  { id: 'friend', label: 'home.mode.friend' },
];

const FREE_MODES: { id: FreeMode; label: MessageKey }[] = [
  { id: 'ai', label: 'home.mode.ai' },
  { id: 'meta', label: 'home.mode.meta' },
  { id: 'practice', label: 'home.mode.practice' },
];

const queueOf = (mode: Mode): Queue => mode === 'ranked' || mode === 'league' || mode === 'challenges' || mode === 'friend' ? mode : 'free';
/** the queues that only Career-enabled servers offer */
const CAREER_QUEUES: readonly Queue[] = ['ranked', 'league', 'challenges'];

/** Home: your deck on your mat, one decision away from a game. */
export function HomeScreen() {
  const navigate = useNavigate();
  const t = useT();
  const decks = useDecks();
  const play = usePlay();
  const [mode, setMode] = useState<Mode>(readPlayMode);
  // the free-play choice comes back when the player returns to Free play or reloads Home
  const [freeMode, setFreeMode] = useState<FreeMode>(() => readFreeMode(mode));
  const [aiOpen, setAiOpen] = useState(false);
  // stays mounted once opened, so it can animate closed
  const [aiLoaded, setAiLoaded] = useState(false);
  if (aiOpen && !aiLoaded) setAiLoaded(true);
  const emailStatus = useEmailStatus().data;
  const emailUnconfirmed = !!emailStatus?.email && !emailStatus.verified && !!emailStatus.mail;
  const roster = useDeckRoster();
  // Career is offered by servers with accounts; it is opt-in, and its screen explains it first
  const serverInfo = useServerInfo().data;
  const career = serverInfo?.career === true;
  // fall back to Free Play when a server does not offer Career queues without overwriting the saved preference
  const activeMode: Mode = serverInfo && !career && CAREER_QUEUES.includes(queueOf(mode)) ? freeMode : mode;
  // a meta, ghost or mirror opponent, or adaptive skill, is described with the solo messages
  const soloReady = useCareerMessages(activeMode === 'meta' || play.aiOptions.adaptive || opponentSource(play.aiOptions.opponentDeckId).kind !== 'roster');
  const selected = roster.find((deck) => deck.id === decks.selectedId) ?? roster[0] ?? null;
  const sleeve = sleeveFor(decks.sleeves, selected);
  const busy = play.phase !== 'idle';
  // Format deck: the player can pick a format list or draw randomly from the pool (public/meta-decks)
  const metaFormats = useMemo(() => [...new Set(decks.metaDecks.map((deck) => deck.format))], [decks.metaDecks]);
  const [metaFormat, setMetaFormat] = useState(() => readJson<string | null>(META_FORMAT_KEY, null));
  const pickedFormat = metaFormat && metaFormats.includes(metaFormat) ? metaFormat : metaFormats[0] ?? null;
  const formatDecks = useMemo(() => (pickedFormat ? metaDecksFor(decks.metaDecks, pickedFormat) : []), [decks.metaDecks, pickedFormat]);
  const [metaDeckFile, setMetaDeckFile] = useState(() => readJson<string | null>(META_DECK_KEY, null));
  const pickedMetaDeck = activeMode === 'meta' && metaDeckFile ? formatDecks.find((deck) => deck.file === metaDeckFile) ?? null : null;
  const ready = activeMode === 'ranked' || activeMode === 'league' || activeMode === 'challenges' || (activeMode === 'meta' ? !!pickedFormat : !!selected);
  // the mat previews the picked deck, or the first list by recorded share while Random deck is chosen
  const metaTop = activeMode === 'meta' ? (pickedMetaDeck ?? formatDecks[0]) : undefined;
  const firstGameDone = useCoach((state) => state.firstGameDone);
  const skipFirstGame = useCoach((state) => state.finish);
  // what staff want everyone to know, e.g. that a contributors server's data may be reset
  const notice = serverInfo?.notice?.trim();
  // a small server runs a few games at once; past that a new game waits for a free slot
  const full = slotsFull(useGameSlots().data);
  const { dragging, dropProps } = useImportDrop();
  useImportPaste();

  useEffect(() => {
    if (!decks.loaded) void decks.refresh();
  }, [decks]);

  // the chosen deck's pictures are looked up and warmed ahead of time (normal satisfies both hand and board), so
  // clicking Play opens straight into art instead of placeholders
  const selectedId = selected?.id;
  useEffect(() => {
    if (!selectedId) return;
    void useDecks.getState().loadList(selectedId)
      .then((deck) => {
        const pics = deckPictures(deck);
        storeCards(pics);
        if (pics.length > 0) warmCards(pics, ['normal'], 'low');
      })
      .catch(() => undefined);
  }, [selectedId]);

  // if the player pinned a specific AI opponent deck, warm its normal art while idle too
  const pinnedOpponentId = activeMode === 'ai' && play.aiOptions.opponentDeckId
    && opponentSource(play.aiOptions.opponentDeckId).kind === 'roster'
    ? play.aiOptions.opponentDeckId
    : null;
  useEffect(() => {
    if (!pinnedOpponentId) return;
    void useDecks.getState().loadList(pinnedOpponentId)
      .then((deck) => {
        const pics = deckPictures(deck);
        if (pics.length > 0) warmCards(pics, ['normal'], 'low');
      })
      .catch(() => undefined);
  }, [pinnedOpponentId]);

  function chooseQueue(queue: Queue) {
    const next: Mode = queue === 'free' ? freeMode : queue;
    setMode(next);
    writeJson(PLAY_MODE_KEY, next);
  }

  function chooseFree(next: FreeMode) {
    setFreeMode(next);
    setMode(next);
    writeJson(PLAY_FREE_MODE_KEY, next);
    writeJson(PLAY_MODE_KEY, next);
  }

  function start() {
    if (activeMode === 'ranked' || activeMode === 'league' || activeMode === 'challenges') {
      navigate(activeMode === 'ranked' ? RANKED_PATH : activeMode === 'league' ? LEAGUE_PATH : CHALLENGES_PATH);
      return;
    }
    if (activeMode === 'meta') {
      if (pickedFormat) void play.playVsAi(pickedMetaDeck ? META_PREFIX + pickedMetaDeck.file : RANDOM_META_PREFIX + pickedFormat);
      return;
    }
    if (!selected) return;
    switch (activeMode) {
      case 'ai':
        void play.playVsAi(selected.id);
        break;
      case 'practice':
        void play.playVsAi(selected.id, { practice: true });
        break;
      case 'friend':
        navigate('/tables', { state: { host: selected.id } });
        break;
    }
  }

  return (
    <div className={styles.home}>
      <aside className={styles.roster} aria-label={t('home.yourDecks')}>
        <header className={styles.rosterHead}>
          <h2>{t('home.yourDecks')}</h2>
          <span className={styles.rosterActions}>
            <Button variant="quiet" size="sm" onClick={() => openImport()}>{t('home.import')}</Button>
            <Button variant="quiet" size="sm" onClick={() => navigate('/decks')}>{t('home.manage')}</Button>
          </span>
        </header>
        <div className={[styles.rosterList, dragging ? styles.dropping : ''].join(' ')} role="list" {...dropProps}>
          {roster.map((deck) => (
            <div role="listitem" key={deck.id}>
              <DeckBox
                deck={deck}
                sleeve={sleeveFor(decks.sleeves, deck)}
                selected={deck.id === selected?.id}
                onSelect={() => decks.select(deck.id)}
                onActivate={() => {
                  decks.select(deck.id);
                  if (activeMode === 'ai') void play.playVsAi(deck.id);
                  if (activeMode === 'practice') void play.playVsAi(deck.id, { practice: true });
                }}
              />
            </div>
          ))}
          {decks.loaded && roster.length === 0 && (
            <p className={styles.empty}>{t('home.empty')}</p>
          )}
        </div>
      </aside>

      <section className={styles.mat} style={{ '--sleeve': sleeve } as CSSProperties}>
        <MatPrint card={metaTop?.cover ?? selected?.cover ?? null} className={styles.matPrint} />
        {notice && <p className={styles.serverNotice} role="note" aria-label={t('home.notice')}>{notice}</p>}
        <div className={styles.deckTitle}>
          {activeMode === 'meta' ? (
            <>
              <h1 className={styles.deckName}>{pickedMetaDeck ? pickedMetaDeck.name : soloReady ? t('solo.metaDeck.title') : ' '}</h1>
              <p className={styles.deckNote}>{pickedFormat ? formatRules(pickedFormat).label : ' '}</p>
            </>
          ) : (
            <>
              <h1 className={styles.deckName}>{selected?.name ?? t('home.chooseDeck')}</h1>
              <p className={styles.deckNote}>{selected?.fromStarter ? t('decks.fromStarter', { count: selected.cardCount }) : selected?.note ?? ' '}</p>
            </>
          )}
        </div>

        <div className={styles.playZone} role="group" aria-labelledby="play-zone-label">
          <div className={styles.zoneHead}>
            <h2 id="play-zone-label" className={styles.zoneLabel}>{t('home.play')}</h2>
            <button type="button" className={styles.guideLink} onClick={() => navigate('/guide')}>
              {t('home.guide')}
            </button>
          </div>
          {emailUnconfirmed && <Suspense fallback={null}><EmailBanner /></Suspense>}
          {!firstGameDone && (
            <div className={styles.firstGame}>
              <p className={styles.firstGameText}>{t('home.firstGame.text')}</p>
              <span className={styles.firstGameActions}>
                <Button variant="quiet" size="sm" onClick={skipFirstGame} disabled={busy}>{t('home.firstGame.skip')}</Button>
                <Button variant="quiet" size="sm" onClick={() => navigate('/guide')} disabled={busy}>{t('home.guide')}</Button>
                <Button variant="print" size="sm" onClick={() => selected && void play.playVsAi(selected.id, { guided: true })} disabled={busy || !selected}>
                  {t('home.firstGame.start')}
                </Button>
              </span>
            </div>
          )}
          <div className={[styles.modes, career ? styles.queues : ''].join(' ')} role="radiogroup" aria-label={t('home.opponent')}>
            {QUEUES.filter((item) => career || !CAREER_QUEUES.includes(item.id)).map((item) => (
              <button
                key={item.id}
                type="button"
                role="radio"
                aria-checked={queueOf(activeMode) === item.id}
                className={[styles.mode, queueOf(activeMode) === item.id ? styles.modeOn : ''].join(' ')}
                onClick={() => chooseQueue(item.id)}
                disabled={busy}
              >
                {t(item.label)}
              </button>
            ))}
          </div>
          {queueOf(activeMode) === 'free' && (
            <div className={styles.freeModes} role="radiogroup" aria-label={t('home.queue.freeLabel')}>
              {FREE_MODES.map((item) => (
                <button
                  key={item.id}
                  type="button"
                  role="radio"
                  aria-checked={activeMode === item.id}
                  className={[styles.freeMode, activeMode === item.id ? styles.freeModeOn : ''].join(' ')}
                  onClick={() => chooseFree(item.id)}
                  disabled={busy}
                >
                  {t(item.label)}
                </button>
              ))}
            </div>
          )}
          {activeMode === 'ai' && (
            <button type="button" className={styles.aiSetup} onClick={() => setAiOpen(true)} disabled={busy}>
              <SlidersHorizontal size={16} aria-hidden="true" />
              <span>{describeAi(
                t,
                play.aiOptions,
                aiDeckLabel(
                  t,
                  play.aiOptions,
                  roster.find((deck) => deck.id === play.aiOptions.opponentDeckId)?.name
                    ?? decks.metaDecks.find((deck) => META_PREFIX + deck.file === play.aiOptions.opponentDeckId)?.name
                    ?? null,
                  soloReady,
                ),
                soloReady ? t('solo.adaptive.summary') : undefined,
              )}</span>
              <span className={styles.aiSetupAction}>{t('home.change')}</span>
            </button>
          )}
          {activeMode === 'meta' && (
            <button type="button" className={styles.aiSetup} onClick={() => setAiOpen(true)} disabled={busy}>
              <SlidersHorizontal size={16} aria-hidden="true" />
              {/* the format's pool deals the AI's deck and the format's rules apply: only its pod size follows the setting */}
              <span>{describeAi(
                t,
                { ...play.aiOptions, rules: 'casual', opponents: pickedFormat && formatRules(pickedFormat).commandZone !== null ? play.aiOptions.opponents : 1 },
                t('ai.summary.metaDeck'),
                soloReady ? t('solo.adaptive.summary') : undefined,
              )}</span>
              <span className={styles.aiSetupAction}>{t('home.change')}</span>
            </button>
          )}
          {activeMode === 'meta' && soloReady && (
            <Suspense fallback={null}>
              <MetaFormatPicker
                formats={metaFormats}
                value={pickedFormat}
                decks={formatDecks}
                deckFile={pickedMetaDeck?.file ?? null}
                disabled={busy}
                onChange={setMetaFormat}
                onDeckChange={setMetaDeckFile}
              />
            </Suspense>
          )}
          {activeMode === 'practice' && <p className={styles.modeNote}>{t('home.practiceNote')}</p>}
          {activeMode === 'friend' && <p className={styles.modeNote}>{t('home.friendNote')}</p>}
          {activeMode === 'ranked' && <p className={styles.modeNote}>{t('home.rankedNote')}</p>}
          {activeMode === 'league' && <p className={styles.modeNote}>{t('home.leagueNote')}</p>}
          {activeMode === 'challenges' && <p className={styles.modeNote}>{t('home.challengesNote')}</p>}
          {full && <p className={styles.modeNote} role="status">{t('home.serverFull')}</p>}
          {play.error && <p className={styles.error} role="alert">{play.error}</p>}
          <div className={styles.playRow}>
            {busy && (
              <Button variant="quiet" onClick={() => void play.cancel()}>{t('home.cancel')}</Button>
            )}
            <Button
              variant="decision"
              size="xl"
              busy={busy}
              disabled={!ready}
              onClick={start}
              className={styles.playButton}
            >
              {t(busy ? (play.phase === 'waitingForGame' ? 'home.shuffling' : 'home.settingUp') : activeMode === 'friend' || activeMode === 'ranked' || activeMode === 'league' || activeMode === 'challenges' ? 'home.continue' : 'home.play')}
            </Button>
          </div>
          {serverInfo?.support && <Suspense fallback={null}><SupportBar place="home" /></Suspense>}
        </div>

        {serverInfo && (
          <div className={styles.boardRow}>
            <Suspense fallback={null}><HomeBoard career={career} /></Suspense>
          </div>
        )}
      </section>
      {aiLoaded && <Suspense fallback={null}><AiSettingsDialog open={aiOpen} onOpenChange={setAiOpen} formatDeck={activeMode === 'meta'} /></Suspense>}
    </div>
  );
}
