import { useQuery } from '@tanstack/react-query';
import { Eye, FlaskConical, X } from 'lucide-react';
import { useState } from 'react';
import { useNavigate } from 'react-router-dom';
import type { DeckCardLists } from '../../core/decks/types';
import { isCommanderFormat } from '../../core/decks/formats';
import { verdictLine, winRate } from '../../core/train/matchup';
import type { BatchJob, JobSpec } from '../../protocol/generated/views';
import { api } from '../connection';
import { registerMessages, useT } from '../i18n';
import messages from '../i18n/en/career';
import { queryClient, useServerState } from '../queries';
import { offeredAiTypes } from '../screens/aiSetup';
import type { AiType } from '../stores/play';
import { useDecks } from '../stores/decks';
import { notify } from '../stores/toasts';
import { Button } from '../ui/Button';
import { DeckSelect } from './DeckSelect';
import { useDeckChoices } from './trainData';
import styles from './Train.module.css';

const JOBS_KEY = ['train', 'matchups'] as const;
const GAME_COUNTS = [10, 20, 50, 100];
const TURN_LIMITS = [30, 45, 60];
const SEAT_LABELS = ['A', 'B', 'C', 'D', 'E', 'F'];
const SKILLS = [{ value: 2, label: 'Casual' }, { value: 4, label: 'Normal' }, { value: 6, label: 'Strong' }];
const KEPT_REPLAYS = 3;
type MatchupFormat = 'duel' | 'commander';
type SeatSetup = { deckId: string | null; ai: AiType };

registerMessages(messages);

function forServer(deck: DeckCardLists): NonNullable<JobSpec['deckA']> {
  const cards = (list: DeckCardLists['cards']) => list.map((card) => ({
    ...card, setCode: card.setCode ?? undefined, cardNumber: card.cardNumber ?? undefined,
  }));
  return { name: deck.name, cards: cards(deck.cards), sideboard: cards(deck.sideboard ?? []) };
}

export function MatchupLab() {
  const navigate = useNavigate();
  const loadList = useDecks((state) => state.loadList);
  const { choices } = useDeckChoices();
  const [seats, setSeats] = useState<SeatSetup[]>(() => SEAT_LABELS.map(() => ({ deckId: null, ai: 'COMPUTER_MAD' })));
  const [seatCount, setSeatCount] = useState(2);
  const [formatOverride, setFormatOverride] = useState<MatchupFormat | null>(null);
  const [games, setGames] = useState(20);
  const [turnLimitOverride, setTurnLimitOverride] = useState<number | null>(null);
  const [skill, setSkill] = useState(4);
  const [minePuzzles, setMinePuzzles] = useState(false);
  const t = useT();
  const aiTypes = offeredAiTypes(useServerState().data?.playerTypes);
  const [busy, setBusy] = useState(false);
  const inferredFormat: MatchupFormat = seats.slice(0, 2).some(({ deckId }) =>
    isCommanderFormat(choices.find((deck) => deck.id === deckId)?.format)) ? 'commander' : 'duel';
  const format: MatchupFormat = formatOverride ?? inferredFormat;
  const activeSeats = seats.slice(0, format === 'commander' ? seatCount : 2);
  const pod = activeSeats.length > 2;
  const maxTurns = turnLimitOverride ?? (pod ? 60 : 30);
  const ready = activeSeats.every(({ deckId }) => !!deckId);
  const jobs = useQuery({
    queryKey: JOBS_KEY,
    queryFn: () => api.soloBatchJobs(),
    refetchInterval: (query) => ((query.state.data ?? []).some((job) => job.status === 'queued' || job.status === 'running') ? 3000 : false),
  });

  async function submit() {
    setBusy(true);
    try {
      const [a, b, ...extraSeats] = await Promise.all(activeSeats.map(async ({ deckId, ai }, i) => {
        if (!deckId) throw new Error(t('solo.batch.missingDeck'));
        const deck = await loadList(deckId);
        return { name: deck.name || `Deck ${SEAT_LABELS[i]}`, deck: forServer(deck), ai, skill };
      }));
      const spec: JobSpec = {
        nameA: a.name,
        nameB: !pod && b.name === a.name ? `${b.name} (B)` : b.name,
        deckA: a.deck,
        deckB: b.deck,
        games,
        maxTurns,
        skillA: a.skill,
        skillB: b.skill,
        aiA: a.ai,
        aiB: b.ai,
        ...(pod && { extraSeats }),
        gameType: pod ? 'Commander Free For All' : format === 'commander' ? 'Commander Two Player Duel' : 'Two Player Duel',
        deckType: format === 'commander' ? 'Variant Magic - Commander' : 'Constructed - Freeform',
        minePuzzles: !pod && minePuzzles,
        keepReplays: KEPT_REPLAYS,
      };
      await api.soloBatchSubmit(spec, 'matchup');
      void queryClient.invalidateQueries({ queryKey: JOBS_KEY });
    } catch (failure) {
      notify('Matchup lab', failure instanceof Error ? failure.message : String(failure));
    } finally {
      setBusy(false);
    }
  }

  function updateSeat(index: number, patch: Partial<SeatSetup>) {
    setSeats((current) => current.map((seat, i) => i === index ? { ...seat, ...patch } : seat));
  }

  const list = (jobs.data ?? []).filter((job) => job.kind === 'matchup' || job.kind === 'versus');
  return (
    <section className={styles.tool} aria-labelledby="matchup-title">
      <header className={styles.toolHead}>
        <h2 id="matchup-title">Matchup lab</h2>
        <p>Test decks against each other with the AI on the server. Run a duel or pick up to six seats for a Commander free-for-all.</p>
      </header>
      <div className={styles.controls}>
        <label className={styles.field}>
          <span>{t('solo.batch.format')}</span>
          <select value={format} onChange={(event) => setFormatOverride(event.target.value as MatchupFormat)}>
            <option value="duel">{t('solo.batch.formatDuel')}</option>
            <option value="commander">{t('solo.batch.formatCommander')}</option>
          </select>
        </label>
        {format === 'commander' && (
          <label className={styles.field}>
            <span>{t('solo.batch.seats')}</span>
            <select value={seatCount} onChange={(event) => { setFormatOverride('commander'); setSeatCount(Number(event.target.value)); }}>
              {SEAT_LABELS.slice(1).map((_, i) => <option key={i + 2} value={i + 2}>{i + 2}</option>)}
            </select>
          </label>
        )}
        {activeSeats.map(({ deckId }, i) => (
          <DeckSelect key={SEAT_LABELS[i]} label={t('solo.batch.deckSeat', { seat: SEAT_LABELS[i] })}
            value={deckId} onChange={(id) => updateSeat(i, { deckId: id })} />
        ))}
        <label className={styles.field}>
          <span>Games</span>
          <select value={games} onChange={(event) => setGames(Number(event.target.value))}>
            {GAME_COUNTS.map((count) => <option key={count} value={count}>{count}</option>)}
          </select>
        </label>
        <label className={styles.field}>
          <span>{t('solo.batch.turnLimit')}</span>
          <select value={maxTurns} aria-describedby="matchup-turn-limit" onChange={(event) => setTurnLimitOverride(Number(event.target.value))}>
            {TURN_LIMITS.map((limit) => <option key={limit} value={limit}>{limit}</option>)}
          </select>
        </label>
        <label className={styles.field}>
          <span>How well the AI plays</span>
          <select value={skill} onChange={(event) => setSkill(Number(event.target.value))}>
            {SKILLS.map((option) => <option key={option.value} value={option.value}>{option.label}</option>)}
          </select>
        </label>
        {aiTypes.length > 1 && activeSeats.map(({ ai }, i) => (
          <label className={styles.field} key={SEAT_LABELS[i]}>
            <span>{t('solo.batch.aiSeat', { seat: SEAT_LABELS[i] })}</span>
            <select value={ai} onChange={(event) => updateSeat(i, { ai: event.target.value as AiType })}>
              {aiTypes.map((type) => <option key={type.value} value={type.value}>{t(type.label)}</option>)}
            </select>
          </label>
        ))}
        {!pod && (
          <label className={styles.check} title={t('solo.batch.mineHint')}>
            <input type="checkbox" checked={minePuzzles} onChange={(event) => setMinePuzzles(event.target.checked)} />
            {t('solo.batch.mine')}
          </label>
        )}
        <Button variant="decision" icon={<FlaskConical size={16} />} busy={busy} disabled={!ready} onClick={() => void submit()}>Run the games</Button>
      </div>
      <p className={styles.quiet} id="matchup-turn-limit">{t('solo.batch.turnLimitHint')}</p>
      <p className={styles.quiet}>Each game is seeded and the decks take turns going first. The server plays a few games at a time, so a big batch takes a while; you can leave this page.</p>

      {jobs.isError && <p className={styles.error} role="alert">Your batches couldn't be loaded.</p>}
      {list.length === 0 && jobs.data && <p className={styles.quiet}>No matchups yet.</p>}
      {list.map((job) => <JobCard key={job.id} job={job} onWatch={(id) => navigate(`/replay/${id}`)} />)}
    </section>
  );
}

function JobCard({ job, onWatch }: { job: BatchJob; onWatch(replayId: string): void }) {
  const t = useT();
  const result = job.result ?? {};
  const pod = !!job.seatNames?.length;
  const names = job.seatNames?.map((name, i) => `${SEAT_LABELS[i]}: ${name}`) ?? [job.nameA, job.nameB];
  const title = names.join(' vs ');
  const rate = winRate(result.winsA ?? 0, result.winsB ?? 0, result.draws ?? 0);
  const open = job.status === 'queued' || job.status === 'running';
  const played = (pod ? (result.winsBySeat ?? []).reduce((sum, wins) => sum + wins, 0)
    : (result.winsA ?? 0) + (result.winsB ?? 0)) + (result.draws ?? 0);
  const firstRate = result.aFirst ? Math.round(((result.aFirstWins ?? 0) / result.aFirst) * 100) : null;
  const closest = (result.closest ?? []).filter((game) => !!game.replayId);
  async function cancel() {
    try {
      await api.soloBatchCancel(job.id!);
      void queryClient.invalidateQueries({ queryKey: JOBS_KEY });
    } catch (failure) {
      notify('Matchup lab', failure instanceof Error ? failure.message : String(failure));
    }
  }
  return (
    <article className={styles.result} aria-label={title}>
      <div className={styles.controls}>
        <b>{title}</b>
        {job.gameType?.includes('Commander') && <span className={styles.quiet}>{t('solo.batch.commanderBadge')}</span>}
        <span className={styles.quiet}>{statusLine(job, played, job.done ?? played + (result.errors ?? 0))}</span>
        {open && <Button size="sm" variant="quiet" icon={<X size={14} />} onClick={() => void cancel()}>Stop</Button>}
      </div>
      {played > 0 && (
        <>
          {!pod && (
            <p className={rate.low > 0.5 || rate.high < 0.5 ? styles.agree : styles.disagree}>
              <b>{job.nameA} wins {percent(rate.rate)}</b> (95% range {percent(rate.low)}–{percent(rate.high)}). {verdictLine(job.nameA ?? 'Deck A', job.nameB ?? 'Deck B', rate)}
            </p>
          )}
          <div className={styles.stats}>
            {pod ? (
              <>
                {names.map((name, i) => {
                  const wins = result.winsBySeat?.[i] ?? 0;
                  return <span key={SEAT_LABELS[i]}>{t('solo.batch.seatScore', { name: name ?? '', wins, rate: percent(wins / played) })}</span>;
                })}
                {!!result.draws && <span>{t('solo.batch.draws', { count: result.draws })}</span>}
              </>
            ) : (
              <span><b>{result.winsA ?? 0}</b>–<b>{result.winsB ?? 0}</b>{result.draws ? <> with <b>{result.draws}</b> drawn</> : null}</span>
            )}
            <span>Average game <b>{((result.turns ?? 0) / played).toFixed(1)}</b> turns</span>
            {!pod && firstRate !== null && <span>{job.nameA} going first wins <b>{firstRate}%</b></span>}
            {result.mined ? <span>{t('solo.batch.mined', { count: result.mined })}</span> : null}
          </div>
        </>
      )}
      {!!result.errors && <p className={styles.error}>{t('solo.batch.failedGames', { count: result.errors })}</p>}
      {closest.length > 0 && (
        <div className={styles.controls}>
          <span className={styles.quiet}>Closest games:</span>
          {closest.map((game) => {
            const winnerIndex = SEAT_LABELS.indexOf(game.winner ?? '');
            const winnerName = (winnerIndex >= 0 ? names[winnerIndex] : undefined) ?? game.winner;
            return (
              <Button key={game.replayId} size="sm" variant="quiet" icon={<Eye size={14} />} onClick={() => onWatch(game.replayId!)}>
                #{(game.n ?? 0) + 1} · {game.winner === 'draw' ? 'draw' : `${winnerName} won`} · {game.turns} turns
              </Button>
            );
          })}
        </div>
      )}
      {job.error && <p className={styles.error}>{job.error}</p>}
    </article>
  );
}

function statusLine(job: BatchJob, played: number, done: number): string {
  switch (job.status) {
    case 'queued': return `Waiting for the server · ${job.games} games`;
    case 'running': return `Playing · ${done} of ${job.games}`;
    case 'cancelled': return `Stopped after ${done} of ${job.games}`;
    case 'failed': return 'Failed';
    default: return `${played} games played`;
  }
}

function percent(value: number): string {
  return `${Math.round(value * 100)}%`;
}
