import { Check, Minus, Plus, Sparkles, ZoomIn } from 'lucide-react';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { createPortal } from 'react-dom';
import { useNavigate, useParams } from 'react-router-dom';
import type { CardView } from '../../protocol/generated/views';
import { api } from '../connection';
import { CardInspect } from '../decks/CardInspect';
import { useCardInfo } from '../decks/cardInfo';
import { groupOf } from '../decks/deckModel';
import { MatchScore } from '../match/MatchScore';
import { useLongPress } from '../match/useLongPress';
import { lessonsFor, useCareerLessons } from '../stores/careerLessons';
import { useEvents, type ConstructState } from '../stores/events';
import { registerMessages, useT } from '../i18n';
import eventMessages from '../i18n/en/events';
import { Button } from '../ui/Button';
import { CardFace } from '../ui/CardFace';
import { warmCards } from '../ui/imageCache';
import { BASICS, countBasics, initialMain, isBasic, toDeckLists, type BasicName } from './buildDeck';
import { applyPlan } from '../../core/decks/sideboardPlans';
import { curveColumns, faceOf, poolEntry, poolKey, type PoolCard } from './pool';
import { SideboardPlanBar } from './SideboardPlanBar';
import styles from './Build.module.css';

registerMessages(eventMessages);

/** Deck building for an event: after a draft or with a sealed pool, and sideboarding between games. */
export function BuildScreen() {
  const { tableId = '' } = useParams();
  const navigate = useNavigate();
  const construct = useEvents((state) => (state.construct?.tableId === tableId ? state.construct : null));
  if (!construct) {
    return (
      <div className={styles.screen}>
        <div className={styles.empty}>
          <h1>Nothing to build</h1>
          <p>Deck building for this event isn't open in this tab.</p>
          <Button variant="print" onClick={() => navigate('/events')}>Back to events</Button>
        </div>
      </div>
    );
  }
  return <Builder key={`${construct.tableId}:${construct.kind}`} construct={construct} />;
}

function Builder({ construct }: { construct: ConstructState }) {
  const submit = useEvents((state) => state.submit);
  const pool = useMemo(
    () => [...Object.values(construct.deck.cards ?? {}), ...Object.values(construct.deck.sideboard ?? {})] as PoolCard[],
    [construct.deck],
  );
  const [main, setMain] = useState<ReadonlySet<string>>(() => initialMain(construct.deck, construct.limited));
  const [basics, setBasicCounts] = useState<Record<BasicName, number>>(() => countBasics(Object.values(construct.deck.cards ?? {}) as PoolCard[]));
  // nothing is saved until the player changes something: the server already holds the deck as it came
  const [touched, setTouched] = useState(false);
  const setBasics = (next: (current: Record<BasicName, number>) => Record<BasicName, number>) => {
    setTouched(true);
    setBasicCounts(next);
  };
  const [colors, setColors] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [preview, setPreview] = useState<{ card: CardView; anchor: DOMRect } | null>(null);
  const [inspected, setInspected] = useState<CardView | null>(null);
  const [screenEl, setScreenEl] = useState<HTMLDivElement | null>(null);
  const entries = useMemo(() => pool.map(poolEntry), [pool]);
  const info = useCardInfo(entries);
  useEffect(() => {
    if (pool.length > 0) warmCards(pool, ['normal'], 'low');
  }, [pool]);
  const cardsById = useMemo(() => {
    const map = new Map<string, PoolCard>();
    for (const card of pool) if (card.id) map.set(card.id, card);
    return map;
  }, [pool]);

  const openInspect = useCallback((card: CardView) => {
    setPreview(null);
    setInspected(card);
  }, []);

  const showPreview = useCallback((card: CardView, event: React.PointerEvent<HTMLElement>) => {
    if (event.pointerType === 'touch' || event.pointerType === 'pen') return;
    setPreview({ card, anchor: event.currentTarget.getBoundingClientRect() });
  }, []);

  // touch has no hover and no right-click: a long press on any card opens it up close (#593)
  useLongPress(screenEl, {
    onLongPress: (target) => {
      if (inspected) return false;
      const el = target.closest<HTMLElement>('[data-build-card-id]');
      const id = el?.dataset.buildCardId;
      const raw = id ? cardsById.get(id) : undefined;
      if (!raw) return false;
      openInspect(faceOf(raw, info));
      return true;
    },
  });

  const inDeck = useMemo(() => pool.filter((card) => main.has(card.id!)), [pool, main]);
  const inPool = useMemo(() => pool.filter((card) => !main.has(card.id!) && !(construct.limited && isBasic(card)) && matchesColors(card, info, colors)), [pool, main, construct.limited, info, colors]);
  const deckColumns = useMemo(() => curveColumns(inDeck, info), [inDeck, info]);
  const poolColumns = useMemo(() => curveColumns(inPool, info), [inPool, info]);
  const landCount = Object.values(basics).reduce((sum, value) => sum + value, 0);
  const total = inDeck.length + (construct.limited ? landCount : 0);
  // sideboarding a constructed deck: the server took it at its starting size, so it can always go back to that, even
  // when a format allows fewer than 60 (a 59-card Freeform deck, #168)
  const [startSize] = useState(() => Object.keys(construct.deck.cards ?? {}).length);
  const minimum = construct.limited ? 40 : Math.min(60, startSize);

  const wire = useMemo(() => toDeckLists(pool, main, construct.limited ? basics : null), [pool, main, basics, construct.limited]);
  const lessons = lessonsFor(useCareerLessons((state) => state.plan), construct.tableId);
  const lesson = construct.kind === 'sideboard' ? lessons?.sideboard ?? null : null;

  // keep the server's copy current, so a timeout submits what's on screen
  useEffect(() => {
    if (construct.submitted || !touched) return;
    const timer = setTimeout(() => api.deckSave(construct.tableId, wire).catch(() => undefined), 1200);
    return () => clearTimeout(timer);
  }, [wire, touched, construct.tableId, construct.submitted]);

  const toggle = (card: PoolCard) => {
    if (construct.submitted) return;
    setPreview(null);
    setTouched(true);
    setMain((current) => {
      const next = new Set(current);
      if (next.has(card.id!)) next.delete(card.id!);
      else next.add(card.id!);
      return next;
    });
  };

  return (
    <div ref={setScreenEl} className={[styles.screen, lesson ? styles.screenLesson : ''].join(' ')}>
      <header className={styles.top}>
        <div>
          <h1 className={styles.title}>{construct.kind === 'construct' ? 'Build your deck' : 'Adjust your deck'}</h1>
          {construct.kind === 'sideboard' && <MatchScore tableId={construct.tableId} />}
        </div>
        <div className={styles.topRight}>
          {construct.deadline && !construct.submitted && <Countdown deadline={construct.deadline} />}
          <div className={styles.count} aria-live="polite">
            <b className={total >= minimum ? styles.countOk : ''}>{total}</b>
            <span>/ {minimum} cards{construct.limited ? ` · ${inDeck.length} spells, ${landCount} lands` : ''}</span>
          </div>
          {construct.submitted ? (
            <span className={styles.submitted}><Check size={18} aria-hidden="true" /> Deck submitted — waiting for the others</span>
          ) : (
            <Button
              variant="decision"
              size="lg"
              busy={busy}
              disabled={total < minimum}
              onClick={async () => {
                setBusy(true);
                await submit(wire);
                setBusy(false);
              }}
            >
              Submit deck
            </Button>
          )}
        </div>
      </header>
      {lesson && <SideboardLesson text={lesson} />}
      {construct.kind === 'sideboard' && !construct.limited && (
        <SideboardPlanBar
          deckName={construct.deck.name}
          disabled={construct.submitted}
          onApply={(plan) => {
            setTouched(true);
            setMain((current) => applyPlan(pool.map((card) => ({ id: card.id!, name: info.get(poolKey(card))?.name ?? card.name ?? '' })), current, plan));
          }}
        />
      )}

      <section className={styles.zone} aria-label={`Card pool, ${inPool.length} cards`}>
        <div className={styles.zoneHead}>
          <h2>Pool <span>{inPool.length}</span></h2>
          <div className={styles.pips} role="group" aria-label="Show colors">
            {BASICS.map((basic) => {
              const on = colors.includes(basic.color);
              return (
                <button
                  key={basic.color}
                  type="button"
                  className={[styles.pip, on ? styles.pipOn : ''].join(' ')}
                  aria-pressed={on}
                  aria-label={`Show ${basic.color} cards`}
                  onClick={() => setColors((current) => (on ? current.filter((color) => color !== basic.color) : [...current, basic.color]))}
                >
                  <i className={`ms ms-cost ms-${basic.symbol}`} aria-hidden="true" />
                </button>
              );
            })}
          </div>
          <p className={styles.tip}>Click a card to move it between the pool and your deck.</p>
        </div>
        <Columns
          columns={poolColumns}
          info={info}
          onClick={toggle}
          onPreview={showPreview}
          onLeave={() => setPreview(null)}
          onInspect={openInspect}
          empty="Every card is in your deck."
        />
      </section>

      <section className={[styles.zone, styles.deckZone].join(' ')} aria-label={`Deck, ${inDeck.length} cards`}>
        <div className={styles.zoneHead}>
          <h2>Deck <span>{inDeck.length}</span></h2>
          {construct.limited && (
            <div className={styles.basics} aria-label="Basic lands">
              {BASICS.map((basic) => (
                <div key={basic.name} className={styles.basic}>
                  <i className={`ms ms-cost ms-${basic.symbol}`} aria-hidden="true" />
                  <button type="button" aria-label={`One less ${basic.name}`} disabled={basics[basic.name] === 0 || construct.submitted} onClick={() => setBasics((current) => ({ ...current, [basic.name]: current[basic.name] - 1 }))}><Minus size={13} /></button>
                  <b aria-label={`${basics[basic.name]} ${basic.name}`}>{basics[basic.name]}</b>
                  <button type="button" aria-label={`One more ${basic.name}`} disabled={construct.submitted} onClick={() => setBasics((current) => ({ ...current, [basic.name]: current[basic.name] + 1 }))}><Plus size={13} /></button>
                </div>
              ))}
              <Button variant="quiet" size="sm" icon={<Sparkles size={15} />} disabled={construct.submitted || inDeck.length === 0} onClick={() => setBasics(() => suggestLands(inDeck, info, minimum - inDeck.length))}>
                Suggest lands
              </Button>
            </div>
          )}
        </div>
        <Columns
          columns={deckColumns}
          info={info}
          onClick={toggle}
          onPreview={showPreview}
          onLeave={() => setPreview(null)}
          onInspect={openInspect}
          empty="Click cards in the pool to add them."
        />
      </section>

      {preview && !inspected && <BuildPreview card={preview.card} anchor={preview.anchor} />}
      <CardInspect card={inspected} onClose={() => setInspected(null)} />
    </div>
  );
}

function Columns({ columns, info, onClick, onPreview, onLeave, onInspect, empty }: {
  columns: { label: string; cards: PoolCard[] }[];
  info: ReadonlyMap<string, CardView>;
  onClick(card: PoolCard): void;
  onPreview(card: CardView, event: React.PointerEvent<HTMLElement>): void;
  onLeave(): void;
  onInspect(card: CardView): void;
  empty: string;
}) {
  const t = useT();
  if (columns.length === 0) return <p className={styles.note}>{empty}</p>;
  return (
    <div className={styles.columns}>
      {columns.map((column) => (
        <div key={column.label} className={styles.column}>
          <span className={styles.columnLabel}>{column.label} <small>{column.cards.length}</small></span>
          <div className={styles.columnCards} style={{ height: 176 + (column.cards.length - 1) * 30 }}>
            {column.cards.map((card, index) => {
              const face = faceOf(card, info);
              const inspectLabel = card.name ? t('events.draft.inspect', { name: card.name }) : t('events.draft.inspectFallback');
              return (
                <div
                  key={card.id}
                  className={styles.cardWrap}
                  data-build-card-id={card.id}
                  style={{ top: index * 30, zIndex: index }}
                  onPointerEnter={(event) => onPreview(face, event)}
                  onPointerLeave={onLeave}
                >
                  <button
                    type="button"
                    className={styles.card}
                    onClick={() => onClick(card)}
                    onContextMenu={(event) => {
                      event.preventDefault();
                      onInspect(face);
                    }}
                    aria-label={card.name}
                  >
                    <CardFace card={face} size="small" />
                  </button>
                  <button
                    type="button"
                    className={styles.inspectButton}
                    aria-label={inspectLabel}
                    title={inspectLabel}
                    onClick={(event) => {
                      event.stopPropagation();
                      onInspect(face);
                    }}
                  >
                    <ZoomIn size={14} aria-hidden="true" />
                  </button>
                </div>
              );
            })}
          </div>
        </div>
      ))}
    </div>
  );
}

/** Floating desktop hover preview beside a hovered sealed/build card (#593). */
function BuildPreview({ card, anchor }: { card: CardView; anchor: DOMRect }) {
  const width = 300;
  const height = width * (88 / 63);
  const gap = 16;
  const back = card.transformable ? card.secondCardFace : undefined;
  const span = back ? width * 1.62 + 12 : width;
  const fitsRight = anchor.right + gap + span <= window.innerWidth - gap;
  const left = fitsRight ? anchor.right + gap : Math.max(gap, anchor.left - gap - span);
  const top = Math.max(12, Math.min(window.innerHeight - height - 12, anchor.top + anchor.height / 2 - height / 2));
  return createPortal(
    <div className={styles.preview} style={{ left, top, width: span }} aria-hidden="true">
      <div className={styles.previewFaces}>
        <CardFace card={card} size="large" priority="high" style={{ width }} />
        {back && <CardFace card={back} face="back" size="normal" priority="high" style={{ width: width * 0.62 }} />}
      </div>
    </div>,
    document.body,
  );
}

function Countdown({ deadline }: { deadline: number }) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);
  const left = Math.max(0, Math.round((deadline - now) / 1000));
  const minutes = Math.floor(left / 60);
  const seconds = String(left % 60).padStart(2, '0');
  return <span className={[styles.countdown, left < 60 ? styles.countdownLow : ''].join(' ')} role="timer">{minutes}:{seconds}</span>;
}

function matchesColors(card: PoolCard, info: ReadonlyMap<string, CardView>, colors: string[]): boolean {
  if (colors.length === 0) return true;
  const color = info.get(poolKey(card))?.color;
  if (!color) return true;
  const own = BASICS.filter((basic) => color[basic.color]).map((basic) => basic.color);
  // colorless cards fit any deck
  return own.length === 0 || own.every((value) => colors.includes(value));
}

/** Basic lands split by the colored mana symbols in the deck's costs. */
function suggestLands(deck: PoolCard[], info: ReadonlyMap<string, CardView>, wanted: number): Record<BasicName, number> {
  const symbols: Record<BasicName, number> = { Plains: 0, Island: 0, Swamp: 0, Mountain: 0, Forest: 0 };
  for (const card of deck) {
    const details = info.get(poolKey(card));
    if (!details || groupOf(details) === 'lands') continue;
    const cost = (details.manaCostLeftStr ?? []).join('');
    for (const basic of BASICS) {
      const matches = cost.match(new RegExp(`\\{[^}]*${basic.symbol.toUpperCase()}[^}]*\\}`, 'g'));
      symbols[basic.name] += matches?.length ?? 0;
    }
  }
  const lands = Math.max(0, wanted);
  const totalSymbols = Object.values(symbols).reduce((sum, value) => sum + value, 0);
  const result: Record<BasicName, number> = { Plains: 0, Island: 0, Swamp: 0, Mountain: 0, Forest: 0 };
  if (totalSymbols === 0 || lands === 0) return result;
  let given = 0;
  for (const basic of BASICS) {
    result[basic.name] = Math.floor((symbols[basic.name] / totalSymbols) * lands);
    given += result[basic.name];
  }
  // hand out the remainder to the colors used most
  const order = [...BASICS].sort((a, b) => symbols[b.name] - symbols[a.name]);
  for (let i = 0; given < lands; i++, given++) result[order[i % order.length].name]++;
  return result;
}

/** A school's word on sideboarding, between the games of its best-of-three final. */
function SideboardLesson({ text }: { text: string }) {
  const t = useT();
  return (
    <aside className={styles.lesson} aria-label={t('match.lesson.sideboard')}>
      <b>{t('match.lesson.sideboard')}</b>
      <p>{text}</p>
    </aside>
  );
}
