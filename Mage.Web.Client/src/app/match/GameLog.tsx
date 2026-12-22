import {
  AlertTriangle, ArrowDownToLine, HelpCircle, Ban, BellRing, BookOpen, Dices, Dot, Flag, Flame, Heart, HeartCrack, History, MessageCircle,
  MessageSquare, Mountain, Pin, PinOff, Shield, Shuffle, Skull, Sparkles, Swords, Trophy, Archive, Zap, X, type LucideIcon,
} from 'lucide-react';
import { memo, useEffect, useMemo, useRef, useState } from 'react';
import { DelayedRelay } from '../../core/game/broadcastDelay';
import { parseDieRoll } from '../../core/game/dieRoll';
import { explainLog } from '../../core/game/logRules';
import type { GameNotice } from '../../core/game/gameSession';
import {
  buildLogRows, cardInk, collectCards, EMOTES, findLogCard, isEmote, mentionedCards, noticeEntry, parseChatMessage, presenceChange,
  recentTurnRows, type LogEntry, type LogIcon, type LogSegment,
} from '../../core/game/gameLog';
import type { CardView, ChatMessage, GameView } from '../../protocol/generated/views';
import { api, events } from '../connection';
import { readJson, writeJson } from '../stores/persist';
import { useSession } from '../stores/session';
import { useSocial } from '../stores/social';
import { IconButton } from '../ui/Button';
import { PromptText } from '../ui/PromptText';
import { useEmotes } from './emotes';
import { matchKeysBlocked } from './keyboard';
import { useMatchUi } from './matchUi';
import { usePresence } from './presence';
import styles from './GameLog.module.css';

const MAX_LINES = 1500;
/** a pinned log stays open while the player plays; kept in this browser */
const PINNED_KEY = 'playmat.logPinned';
/** distance from the bottom of the scroll list that still counts as pinned to the latest line */
const STICKY_BOTTOM_PX = 32;

const ICONS: Record<LogIcon, LucideIcon> = {
  turn: Dot,
  cast: Sparkles,
  land: Mountain,
  ability: Zap,
  trigger: BellRing,
  attack: Swords,
  block: Shield,
  damage: Flame,
  lifeGain: Heart,
  lifeLoss: HeartCrack,
  draw: BookOpen,
  discard: ArrowDownToLine,
  counter: Ban,
  destroy: Skull,
  exile: Archive,
  mulligan: Shuffle,
  dice: Dices,
  win: Trophy,
  lose: Flag,
  chat: MessageCircle,
  error: AlertTriangle,
  info: Dot,
};

/** Game chat and the game's running log, joined once per game (not for replays, which bring their own log). */
function useGameChat(
  gameId: string,
  view: GameView | null,
  live: boolean,
  delayMs: number,
  cards: { current: Map<string, CardView> },
  inOrder?: (run: () => void) => void,
) {
  // the latest view, read when a line arrives: it says whose turn the line belongs to
  const latest = useRef(view);
  useEffect(() => {
    latest.current = view;
  }, [view]);
  const [chatId, setChatId] = useState<string | null>(null);
  const [entries, setEntries] = useState<LogEntry[]>([]);
  const [unread, setUnread] = useState(0);
  // watching with a broadcast delay: the log keeps pace with the delayed board, or it would give the game away
  const [relay] = useState(() => new DelayedRelay<() => void>((show) => show()));
  useEffect(() => relay.setDelay(delayMs), [relay, delayMs]);
  useEffect(() => () => relay.dispose(), [relay]);

  // a login after a dropped connection is a new server session, which isn't in the game's chat: join it again, or
  // the log stops at the drop
  const loginCount = useSession((state) => state.loginCount);
  useEffect(() => {
    if (!live) return;
    let cancelled = false;
    let joined: string | null = null;
    api.chatFindByGame(gameId)
      .then(async (id) => {
        if (cancelled || !id) return;
        await api.chatJoin(id, useSession.getState().userName);
        if (cancelled) {
          api.chatLeave(id).catch(() => undefined);
          return;
        }
        joined = id;
        setChatId(id);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
      setChatId(null);
      // after a new login the old session's membership is gone with it: leaving now would race the join again
      if (useSession.getState().loginCount !== loginCount) return;
      useEmotes.getState().clear();
      usePresence.getState().clear();
      if (joined) api.chatLeave(joined).catch(() => undefined);
    };
  }, [gameId, live, loginCount]);

  // line ids run on across a rejoin: the lines from before it stay in the log
  const seq = useRef(0);
  useEffect(() => {
    if (!chatId) return;
    return events.on('CHATMESSAGE', (message: ChatMessage, event) => {
      if (event.objectId !== chatId) return;
      const parsed = parseChatMessage(message, `c${seq.current++}`);
      if (!parsed) return;
      const me = useSession.getState().userName;
      const fromOther = parsed.tone !== 'chat' || parsed.who !== me;
      const show = () => {
        const current = latest.current;
        const entry = parsed.turn !== null && parsed.turn === current?.turn && current.activePlayerName
          ? { ...parsed, turnOwner: current.activePlayerName }
          : parsed;
        setEntries((current) => [...current, entry].slice(-MAX_LINES));
        const die = parseDieRoll(entry);
        if (die) {
          const sourceCard = die.sourceName
            ? findLogCard(cards.current, { kind: 'card', name: die.sourceName, objectId: die.sourceObjectId, color: null, alternativeName: null }) ?? null
            : null;
          useMatchUi.getState().setDieRoll({ key: seq.current, roll: die, sourceCard });
        }
        const presence = message.messageType === 'STATUS' ? presenceChange(entry.text) : null;
        if (presence) usePresence.getState().set(presence.name, presence.online);
        if (entry.tone !== 'chat') return;
        const muted = !!useEmotes.getState().muted[gameId];
        if (fromOther && muted) return;
        if (entry.who && isEmote(entry.text)) useEmotes.getState().show(entry.who, entry.text);
        if (fromOther) setUnread((count) => count + 1);
      };
      // the game's own lines show with the board they belong to (pacing.ts): "X wins" after the swing that won it;
      // one's own words show at once
      if (parsed.tone !== 'chat' && inOrder) inOrder(show);
      else if (fromOther) relay.push(show);
      else show();
    });
  }, [chatId, gameId, relay, inOrder, cards]);

  const send = (text: string) => {
    if (chatId && text.trim()) api.chatSendMessage(chatId, useSession.getState().userName, text.trim()).catch(() => undefined);
  };
  return { entries, send, ready: !!chatId, unread, clearUnread: () => setUnread(0) };
}

/** Recorded log lines, parsed once each however often the replay passes them. */
const parsedReplayLines = new WeakMap<ChatMessage, LogEntry | null>();
let replaySeq = 0;

function replayEntries(log: readonly ChatMessage[]): LogEntry[] {
  const entries: LogEntry[] = [];
  for (const message of log) {
    let entry = parsedReplayLines.get(message);
    if (entry === undefined) {
      entry = parseChatMessage(message, `r${replaySeq++}`);
      parsedReplayLines.set(message, entry);
    }
    if (entry) entries.push(entry);
  }
  return entries.slice(-MAX_LINES);
}

export function GameLog({ gameId, notices, canChat, view, replayLog, delayMs = 0, inOrder }: {
  gameId: string;
  notices: GameNotice[];
  canChat: boolean;
  view: GameView | null;
  /** replays: the log up to the moment shown */
  replayLog?: readonly ChatMessage[];
  /** watching: the broadcast delay, which the log keeps too */
  delayMs?: number;
  /** runs a log line in the game's order, behind the board it belongs to (GameSession.inOrder; also delayed) */
  inOrder?: (run: () => void) => void;
}) {
  const open = useMatchUi((state) => state.logOpen);
  const scope = useMatchUi((state) => state.logScope);
  const toggle = useMatchUi((state) => state.toggleLog);
  const setScope = useMatchUi((state) => state.setLogScope);
  const muted = useEmotes((state) => !!state.muted[gameId]);
  const toggleMute = useEmotes((state) => state.toggleMute);
  const myName = useSession((state) => state.userName);
  const ignored = useSocial((state) => state.ignored);
  // every card seen this game, so lines about cards that left the table can still show them
  const cards = useRef(new Map<string, CardView>());
  useEffect(() => {
    collectCards(view, cards.current);
  }, [view]);
  const live = useGameChat(gameId, view, !replayLog, delayMs, cards, inOrder);
  const recorded = useMemo(() => (replayLog ? replayEntries(replayLog) : null), [replayLog]);
  const chat = recorded ? { ...live, entries: recorded } : live;
  const [draft, setDraft] = useState('');
  const [eventsOnly, setEventsOnly] = useState(false);
  const [pinned, setPinned] = useState(() => readJson(PINNED_KEY, false));
  const list = useRef<HTMLOListElement>(null);
  const drawer = useRef<HTMLElement>(null);
  const toggleRef = useRef<HTMLDivElement>(null);
  const stickToBottom = useRef(true);
  const prevRowCount = useRef(0);
  const [scrolledUp, setScrolledUp] = useState(false);
  const [unseenRows, setUnseenRows] = useState(0);
  // an open log closes on Escape or a click elsewhere on the table, unless it's pinned (#249)
  useEffect(() => {
    if (!open || pinned) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.defaultPrevented || matchKeysBlocked()) return;
      // the log takes this Escape: it doesn't also cancel the question on the table
      event.preventDefault();
      toggle(false);
    };
    const onPointer = (event: PointerEvent) => {
      const target = event.target;
      if (!(target instanceof Node) || drawer.current?.contains(target) || toggleRef.current?.contains(target)) return;
      // a card or viewer opened from the log is part of reading it
      if (target instanceof Element && target.closest('[role="dialog"], [role="alertdialog"], [role="menu"]')) return;
      toggle(false);
    };
    window.addEventListener('keydown', onKey, true);
    document.addEventListener('pointerdown', onPointer, true);
    return () => {
      window.removeEventListener('keydown', onKey, true);
      document.removeEventListener('pointerdown', onPointer, true);
    };
  }, [open, pinned, toggle]);
  const pin = () => {
    writeJson(PINNED_KEY, !pinned);
    setPinned(!pinned);
  };
  // every card seen this game, so lines about cards that left the table can still show them
  const rows = useMemo(() => {
    // the server's errors, and its messages to this player alone (why a block was refused, for one)
    const errors = notices.filter((notice) => notice.kind === 'error' || notice.kind === 'personal').map((notice) => noticeEntry(`n${notice.id}`, notice.text, notice.at));
    const blocked = new Set(ignored.map((name) => name.toLowerCase()));
    const heard = blocked.size > 0 ? chat.entries.filter((entry) => entry.tone !== 'chat' || !entry.who || !blocked.has(entry.who.toLowerCase())) : chat.entries;
    const visible = (muted ? heard.filter((entry) => entry.tone !== 'chat' || entry.who === myName) : heard)
      .filter((entry) => !eventsOnly || entry.tone !== 'chat');
    // stable sort: lines from the same moment keep the order the server sent them in
    const entries = [...visible, ...errors].sort((a, b) => a.at - b.at);
    return buildLogRows(entries, myName);
  }, [chat.entries, notices, muted, myName, ignored, eventsOnly]);

  const shownRows = useMemo(() => (scope === 'recent' ? recentTurnRows(rows) : rows), [rows, scope]);
  const recapCards = useMemo(() => (scope === 'recent' ? mentionedCards(shownRows) : []), [shownRows, scope]);

  useEffect(() => {
    if (open) chat.clearUnread();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, chat.unread]);

  // Reset sticky-bottom when opening the log or switching scope so the latest lines are visible.
  useEffect(() => {
    if (!open) return;
    stickToBottom.current = true;
    setScrolledUp(false);
    setUnseenRows(0);
    prevRowCount.current = shownRows.length;
    list.current?.scrollTo({ top: list.current.scrollHeight });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, scope]);

  // Only auto-scroll on new rows when the player is already near the bottom of the log.
  useEffect(() => {
    if (!open) {
      prevRowCount.current = shownRows.length;
      return;
    }
    const delta = shownRows.length - prevRowCount.current;
    prevRowCount.current = shownRows.length;
    if (stickToBottom.current) {
      list.current?.scrollTo({ top: list.current.scrollHeight });
    } else if (delta > 0) {
      setUnseenRows((count) => count + delta);
    }
  }, [shownRows.length, open]);

  const onListScroll = () => {
    const el = list.current;
    if (!el) return;
    const atBottom = el.scrollHeight - el.scrollTop - el.clientHeight <= STICKY_BOTTOM_PX;
    stickToBottom.current = atBottom;
    setScrolledUp(!atBottom);
    if (atBottom) setUnseenRows(0);
  };

  const jumpToLatest = () => {
    stickToBottom.current = true;
    setScrolledUp(false);
    setUnseenRows(0);
    list.current?.scrollTo({ top: list.current.scrollHeight });
  };

  return (
    <>
      <div ref={toggleRef} className={styles.toggle}>
        <div className={styles.toggleButton}>
          <IconButton
            label={open ? 'Close log and chat' : 'Open log and chat'}
            icon={<MessageSquare size={22} />}
            pressed={open && scope === 'all'}
            onClick={() => {
              if (open && scope === 'recent') setScope('all');
              else toggle(undefined, 'all');
            }}
          />
          {chat.unread > 0 && !open && <span className={styles.badge}>{chat.unread}</span>}
        </div>
        <IconButton
          label="What just happened (since your last turn)"
          icon={<History size={20} />}
          pressed={open && scope === 'recent'}
          onClick={() => {
            if (open && scope === 'recent') toggle(false);
            else toggle(true, 'recent');
          }}
        />
      </div>
      {open && (
        <aside ref={drawer} className={styles.drawer} aria-label="Game log and chat">
          <header className={styles.head}>
            <h2>{scope === 'recent' ? 'What happened' : 'Log'}</h2>
            <div className={styles.headActions}>
              {canChat && (
                <button type="button" className={styles.mute} aria-pressed={muted} onClick={() => toggleMute(gameId)}>
                  {muted ? 'Unmute opponent' : 'Mute opponent'}
                </button>
              )}
              <IconButton
                label={pinned ? 'Unpin the log: a click elsewhere or Escape closes it' : 'Pin the log open while you play'}
                icon={pinned ? <PinOff size={20} /> : <Pin size={20} />}
                pressed={pinned}
                onClick={pin}
              />
              <IconButton label="Close log" icon={<X size={20} />} onClick={() => toggle(false)} />
            </div>
          </header>
          <div className={styles.filters} role="group" aria-label="Log view">
            <button type="button" className={styles.filterChip} aria-pressed={scope === 'all'} onClick={() => setScope('all')}>
              All
            </button>
            <button type="button" className={styles.filterChip} aria-pressed={scope === 'recent'} onClick={() => setScope('recent')}>
              Since last turn
            </button>
            <button type="button" className={styles.filterChip} aria-pressed={eventsOnly} onClick={() => setEventsOnly((v) => !v)}>
              Events only
            </button>
          </div>
          {scope === 'recent' && recapCards.length > 0 && (
            <div className={styles.recapCards} aria-label="Cards involved">
              <span className={styles.recapLabel}>Cards:</span>
              {recapCards.map((segment, index) => (
                <Segment key={`${segment.objectId ?? segment.name}-${index}`} segment={segment} cards={cards} />
              ))}
            </div>
          )}
          <div className={styles.listWrap}>
            <ol ref={list} className={styles.lines} onScroll={onListScroll}>
              {shownRows.length === 0 && (
                <li className={styles.empty}>
                  {scope === 'recent' ? 'Nothing has happened since your last turn yet.' : "The game's events will show here."}
                </li>
              )}
              {shownRows.map((row) => (row.kind === 'separator'
                ? (
                  <li key={row.key} className={[styles.separator, row.mine ? styles.separatorMine : ''].join(' ')}>
                    <span>Turn {row.turn}{row.player ? ` · ${row.mine ? 'You' : row.player}` : ''}</span>
                  </li>
                )
                : <LogLine key={row.key} entry={row.entry} cards={cards} />))}
            </ol>
            {scrolledUp && (
              <button type="button" className={styles.jumpLatest} onClick={jumpToLatest}>
                {unseenRows > 0 ? `Jump to latest (${unseenRows} new)` : 'Jump to latest'}
              </button>
            )}
          </div>
          {canChat && (
            <footer className={styles.foot}>
              <div className={styles.emotes}>
                {EMOTES.map((emote) => (
                  <button key={emote} type="button" className={styles.emote} onClick={() => chat.send(emote)} disabled={!chat.ready}>{emote}</button>
                ))}
              </div>
              <form
                className={styles.form}
                onSubmit={(event) => {
                  event.preventDefault();
                  chat.send(draft);
                  setDraft('');
                }}
              >
                <input
                  className={styles.input}
                  value={draft}
                  onChange={(event) => setDraft(event.target.value)}
                  placeholder={chat.ready ? 'Say something' : 'Joining chat…'}
                  disabled={!chat.ready}
                  aria-label="Chat message"
                  maxLength={400}
                />
              </form>
            </footer>
          )}
        </aside>
      )}
    </>
  );
}

const LogLine = memo(function LogLine({ entry, cards }: { entry: LogEntry; cards: { current: Map<string, CardView> } }) {
  const Icon = ICONS[entry.icon];
  // the rule behind a game line, on request (S009)
  const notes = useMemo(() => (entry.tone === 'game' ? explainLog(entry.text) : []), [entry.tone, entry.text]);
  const [open, setOpen] = useState(false);
  return (
    <li className={[styles.line, styles[entry.tone]].join(' ')}>
      <Icon className={[styles.icon, styles[`icon_${entry.icon}`] ?? ''].join(' ')} size={16} aria-hidden="true" />
      <span className={styles.body}>
        {entry.who && <b>{entry.who}: </b>}
        {entry.segments.map((segment, index) => <Segment key={index} segment={segment} cards={cards} />)}
        {notes.length > 0 && (
          <button
            type="button"
            className={styles.why}
            aria-expanded={open}
            aria-label={open ? 'Hide the rule behind this' : 'Why did that happen?'}
            title="Why did that happen?"
            onClick={() => setOpen((value) => !value)}
          >
            <HelpCircle size={13} aria-hidden="true" />
          </button>
        )}
        {open && notes.map((note) => (
          <span key={note.id} className={styles.rule}>
            <b>{note.title}</b>
            {note.rule !== '—' && <small> · rule {note.rule}</small>}
            <span>{note.text}</span>
          </span>
        ))}
      </span>
    </li>
  );
});

function Segment({ segment, cards }: { segment: LogSegment; cards: { current: Map<string, CardView> } }) {
  const setZoom = useMatchUi((state) => state.setZoom);
  const openDetail = useMatchUi((state) => state.openDetail);
  if (segment.kind === 'text') return <PromptText text={segment.text} preserveSpaces />;
  if (segment.kind === 'player') return <span className={styles.player}>{segment.name}</span>;
  // looked up when used: the card may have moved since the line was written
  const find = () => findLogCard(cards.current, segment);
  return (
    <button
      type="button"
      className={[styles.card, styles[`ink_${cardInk(segment.color) ?? 'none'}`] ?? ''].join(' ')}
      onPointerEnter={(event) => {
        const card = find();
        if (card) setZoom({ card, x: event.clientX, y: event.clientY, anchor: event.currentTarget });
      }}
      onPointerLeave={() => setZoom(null)}
      onClick={() => {
        const card = find();
        if (card?.id) openDetail({ id: card.id, card });
      }}
      aria-label={`${segment.name}, show card`}
    >
      {segment.name}
    </button>
  );
}
