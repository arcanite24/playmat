import { Eye, MessageSquare } from 'lucide-react';
import { useEffect, useMemo, useState, type ReactNode } from 'react';
import type { Command, Interaction } from '../../core/game/interaction';
import { faceDownPileChoice } from '../../core/game/interaction';
import type { Prompt } from '../../core/game/prompt';
import { abilityChooserSource, stripMarkup } from '../../core/game/prompt';
import { parseManaAbility, parseManaColor } from '../../core/game/manaChoices';
import { dungeonCardByName, isDungeonChoice, roomChoice, type Dungeon, type RoomChoice } from '../../core/game/dungeon';
import { ManaPicker } from './ManaPicker';
import { isStackAbility } from '../../core/game/cards';
import { matchProgress } from '../../core/game/matchProgress';
import { gameResult, isChallengeVictory, matchResult } from '../../core/game/matchResult';
import type { CardView, GameEndView, GameView } from '../../protocol/generated/views';
import { partitionChoices } from '../../core/game/smartChoices';
import { useT, type MessageKey } from '../i18n';
import { Button } from '../ui/Button';
import { KeyTip } from '../ui/KeyTip';
import { AbilityCard } from '../ui/AbilityCard';
import { CardFace } from '../ui/CardFace';
import { PromptText } from '../ui/PromptText';
import { cleanText } from '../ui/text';
import './matchMessages';
import { useChoiceKeyboard } from './useChoiceKeyboard';
import { useMatchUi } from './matchUi';
import { useKeyboardHints } from './useKeyboardHints';
import { stampArt } from './touches';
import { usePaintedArt } from '../career/careerArt';
import styles from './Overlays.module.css';

/**
 * Hovering a card in an overlay opens the large card beside it, as on the table (#147): the zoom follows the element
 * itself, since these cards aren't on the table. A finger long-presses instead (CardDetail finds them by data-card-id).
 */
function useHoverZoom(sleeve?: string) {
  const setZoom = useMatchUi((state) => state.setZoom);
  return (card: CardView) => ({
    onPointerEnter: (event: React.PointerEvent<HTMLElement>) => {
      if (event.pointerType !== 'touch') setZoom({ card, x: event.clientX, y: event.clientY, sleeve, anchor: event.currentTarget });
    },
    onPointerLeave: () => setZoom(null),
  });
}

/** Opening hand, shown large: keep it or mulligan. */
export function MulliganOverlay({ hand, interaction, sleeve, onCommand }: {
  hand: CardView[];
  interaction: Interaction;
  sleeve: string;
  onCommand(command: Command): void;
}) {
  const prompt = interaction.prompt;
  const keyboard = useChoiceKeyboard(prompt?.kind === 'ask');
  const hints = useKeyboardHints();
  const zoom = useHoverZoom(sleeve);
  if (!prompt || prompt.kind !== 'ask') return null;
  return (
    <div ref={keyboard} tabIndex={-1} className={styles.scrim} role="dialog" aria-modal="true" aria-labelledby="mulligan-title">
      <div className={styles.center}>
        <h2 id="mulligan-title" className={styles.bigTitle}>Opening hand</h2>
        <p className={styles.subtitle}>{prompt.text}</p>
        <div className={styles.handRow}>
          {hand.map((card) => (
            <div key={card.id} className={styles.handCard} data-card-id={card.id} {...zoom(card)}>
              <CardFace card={card} sleeve={sleeve} size="normal" />
            </div>
          ))}
        </div>
        <div className={styles.buttons}>
          <KeyTip keys="Alt+1 / Alt+Enter">
            <Button data-secondary aria-keyshortcuts="Alt+Enter Alt+1" variant="print" size="lg" onClick={() => onCommand({ type: 'boolean', value: true })}>{prompt.yesLabel}{hints && <kbd aria-hidden="true">Alt+1</kbd>}</Button>
          </KeyTip>
          <Button data-primary variant="decision" size="xl" onClick={() => onCommand({ type: 'boolean', value: false })}>{prompt.noLabel}</Button>
        </div>
      </div>
    </div>
  );
}

/** Controlled or local "See the board" state shared by CardPicker and ChoicePanel. */
function usePeekState(peeking?: boolean, onPeekChange?: (peeking: boolean) => void): [boolean, (next: boolean) => void] {
  const [local, setLocal] = useState(false);
  return [peeking ?? local, onPeekChange ?? setLocal];
}

/**
 * Choose among cards: off-board cards (library search, revealed cards) or the hand during a London mulligan.
 * Each click toggles a card; the server answers with the updated choice. Only the cards that can be chosen are shown
 * (a library search shows the lands it allows, not the whole library); Show all brings back the rest, greyed.
 */
export function CardPicker({ title, cards, interaction, sleeve, footer, peeking, onPeekChange, onCommand }: {
  title: string;
  cards: CardView[];
  interaction: Interaction;
  sleeve: string;
  /** more ways to answer, beside the main button */
  footer?: ReactNode;
  peeking?: boolean;
  onPeekChange?(peeking: boolean): void;
  onCommand(command: Command): void;
}) {
  const [hidden, setHidden] = usePeekState(peeking, onPeekChange);
  const keyboard = useChoiceKeyboard(!hidden);
  const hints = useKeyboardHints();
  const [showAll, setShowAll] = useState(false);
  const zoom = useHoverZoom(sleeve);
  const main = interaction.mainButton;
  const choosable = cards.filter((card) => interaction.clickable.has(card.id!) || interaction.selected.has(card.id!));
  const others = cards.length - choosable.length;
  const shown = showAll ? cards : choosable;
  if (hidden) {
    return (
      <div className={styles.peek}>
        <Button variant="decision" onClick={() => setHidden(false)}>Back to choice</Button>
      </div>
    );
  }
  return (
    <div ref={keyboard} tabIndex={-1} className={styles.scrim} role="dialog" aria-modal="true" aria-label={title}>
      <div className={styles.panel}>
        <header className={styles.panelHead}>
          <h2 className={styles.panelTitle}>{cards.length > 0 && cards.every(isStackAbility) ? 'Choose an ability' : cleanText(title)}</h2>
          {others > 0 && (
            <Button variant="quiet" size="sm" aria-pressed={showAll} onClick={() => setShowAll(!showAll)}>
              {showAll ? 'Only what can be chosen' : `Show all (${cards.length})`}
            </Button>
          )}
          <Button variant="quiet" size="sm" onClick={() => setHidden(true)}>See the board</Button>
        </header>
        <p className={styles.panelText}><PromptText text={interaction.headline} /></p>
        {shown.length === 0 && <p className={styles.panelText}>None of these can be chosen.</p>}
        <div className={styles.grid}>
          {shown.map((card) => {
            const id = card.id!;
            const clickable = interaction.clickable.has(id);
            const selected = interaction.selected.has(id);
            const ability = isStackAbility(card) ? card : null;
            const name = ability ? `${ability.sourceCard?.name ?? 'Ability'}: ${(ability.rules ?? []).map(stripMarkup).join(' ')}` : card.name;
            return (
              <button
                key={id}
                data-choice
                type="button"
                className={[styles.pick, clickable ? styles.pickable : styles.unpickable, selected ? styles.picked : ''].join(' ')}
                disabled={!clickable}
                aria-pressed={selected}
                data-card-id={id}
                aria-label={`${name}${selected ? ', chosen' : ''}`}
                onClick={() => onCommand({ type: 'uuid', id })}
                {...zoom(card)}
              >
                {ability ? <AbilityCard ability={ability} sleeve={sleeve} /> : <CardFace card={card} sleeve={sleeve} size="normal" />}
              </button>
            );
          })}
        </div>
        {(main || footer || interaction.secondaryButtons.length > 0) && (
          <footer className={styles.panelFoot}>
            {footer}
            {interaction.secondaryButtons.map((button, index) => (
              <KeyTip key={button.label} keys={[button.label === 'Cancel' ? 'Esc' : null, index < 10 ? `Alt+${(index + 1) % 10}` : null].filter(Boolean).join(' / ')}>
                <Button data-secondary data-cancel={button.label === 'Cancel' || undefined} variant="quiet" size="lg" onClick={() => onCommand(button.command)}>{button.label}{hints && index < 10 && <kbd aria-hidden="true">Alt+{(index + 1) % 10}</kbd>}</Button>
              </KeyTip>
            ))}
            {main && <Button data-primary variant="decision" size="lg" onClick={() => onCommand(main.command)}>{main.label}</Button>}
          </footer>
        )}
      </div>
    </div>
  );
}

interface PeekProps {
  peeking?: boolean;
  onPeekChange?(peeking: boolean): void;
}

/** Choices that don't live on the board: modes, named choices, piles, numbers. */
export function ChoicePanel({ prompt, onCommand, xLimit = null, startAtLimit = false, sourceId, sourceInHand = false, stackActive = false, dungeon = null, revealedCards = null, sleeve, view = null, myPlayerId = null, peeking, onPeekChange }: {
  prompt: Prompt;
  sourceId?: string | null;
  /** true when a single-option ability prompt comes from a card in hand (e.g. Cycling while unable to cast) */
  sourceInHand?: boolean;
  /** true when the stack currently has spells or abilities waiting to resolve */
  stackActive?: boolean;
  /** the player's dungeon, for the "which room next" question */
  dungeon?: Dungeon | null;
  /** revealed cards for a face-up/face-down pile question (Curator of Destinies, #485) */
  revealedCards?: CardView[] | null;
  sleeve?: string;
  view?: GameView | null;
  myPlayerId?: string | null;
  onCommand(command: Command): void;
  /** announcing X: the most the player could pay (see xLimit), when the server sets no real limit */
  xLimit?: number | null;
  /** Start X at the most you can pay: the chooser starts at xLimit instead of the minimum */
  startAtLimit?: boolean;
} & PeekProps) {
  const t = useT();
  const hints = useKeyboardHints();
  const zoom = useHoverZoom();
  const [hidden, setHidden] = usePeekState(peeking, onPeekChange);
  const peek: PeekProps = { peeking: hidden, onPeekChange: setHidden };
  switch (prompt.kind) {
    case 'chooseAbility': {
      const mana = prompt.choices.map((choice) => parseManaAbility(choice.text));
      if (mana.length > 1 && mana.every((choice) => choice !== null)) {
        return <ManaPicker title={t('match.mana.choose')} choices={mana} sourceId={sourceId} {...peek}
          onPick={(index) => onCommand({ type: 'uuid', id: prompt.choices[index].id })}
          onCancel={() => onCommand({ type: 'uuid', id: null })} />;
      }
      // the server asks even with one ability, to confirm one that sacrifices its source or cycles from hand: say so plainly
      const source = prompt.choices.length === 1 ? abilityChooserSource(prompt.text) : null;
      const handNote = prompt.choices.length === 1 && sourceInHand
        ? t(stackActive ? 'match.ability.onlyOnStack' : 'match.ability.onlyNow')
        : null;
      return (
        <PanelShell title={source ? t('match.ability.one', { name: source }) : prompt.text || 'Choose one'} {...peek}>
          {handNote && <p className={styles.panelText}>{handNote}</p>}
          <div className={styles.options}>
            {prompt.choices.map((choice, index) => (
              <button key={choice.id} data-choice type="button" className={styles.option} onClick={() => onCommand({ type: 'uuid', id: choice.id })}>
                <span className={styles.optionKey} aria-hidden="true">{index < 10 ? (index + 1) % 10 : ''}</span>
                {/* the server numbers its choices; the key already shows the number */}
                <span><PromptText text={stripMarkup(choice.text).replace(/^\d+\.\s*/, '')} /></span>
              </button>
            ))}
          </div>
          {/* backing out: nothing is cast or activated */}
          <footer className={styles.panelFoot}>
            <KeyTip keys="Esc / Alt+1">
              <Button data-secondary data-cancel variant="quiet" onClick={() => onCommand({ type: 'uuid', id: null })}>{t('match.ability.cancel')}{hints && <kbd aria-hidden="true">Alt+1</kbd>}</Button>
            </KeyTip>
          </footer>
        </PanelShell>
      );
    }
    case 'chooseChoice':
      return <ChoiceList key={`${prompt.choice.message ?? prompt.text}:${prompt.choice.choices?.length ?? 0}`} prompt={prompt} onCommand={onCommand} sourceId={sourceId} view={view} myPlayerId={myPlayerId} {...peek} />;
    case 'choosePile':
      return (
        <PanelShell title={prompt.text || 'Choose a pile'} wide {...peek}>
          <div className={styles.piles}>
            {[prompt.pile1, prompt.pile2].map((pile, index) => (
              <button key={index} data-choice type="button" className={styles.pileChoice} onClick={() => onCommand({ type: 'boolean', value: index === 0 })}>
                <span className={styles.pileLabel}>Pile {index + 1} · {pile.length} {pile.length === 1 ? 'card' : 'cards'}</span>
                <div className={styles.pileCards}>
                  {pile.map((card) => <div key={card.id} className={styles.pileCard} data-card-id={card.id} {...zoom(card)}><CardFace card={card} size="small" /></div>)}
                </div>
              </button>
            ))}
          </div>
        </PanelShell>
      );
    case 'amount':
      return <AmountChooser prompt={prompt} onCommand={onCommand} limit={xLimit} startAtLimit={startAtLimit} {...peek} />;
    case 'multiAmount':
      return <MultiAmountChooser prompt={prompt} onCommand={onCommand} {...peek} />;
    case 'ask': {
      const choice = roomChoice(prompt, dungeon);
      if (choice) return <RoomChooser choice={choice} dungeon={dungeon} onCommand={onCommand} {...peek} />;
      const pile = faceDownPileChoice(prompt);
      if (pile) {
        const faceUp = revealedCards ?? [];
        const faceDownCount = pile.faceDownCount ?? Math.max(0, 5 - faceUp.length);
        const faceUpCount = pile.faceUpCount ?? faceUp.length;
        return (
          <PanelShell title={prompt.text || 'Choose a pile'} wide {...peek}>
            <div className={styles.piles}>
              <button data-choice type="button" className={styles.pileChoice} onClick={() => onCommand({ type: 'boolean', value: true })}>
                <span className={styles.pileLabel}>Face-down pile · {faceDownCount} {faceDownCount === 1 ? 'card' : 'cards'}</span>
                <div className={styles.pileCards}>
                  {Array.from({ length: faceDownCount }, (_, index) => (
                    <div key={index} className={styles.pileCard}><CardFace card={{}} hidden sleeve={sleeve} size="small" /></div>
                  ))}
                </div>
              </button>
              <button data-choice type="button" className={styles.pileChoice} onClick={() => onCommand({ type: 'boolean', value: false })}>
                <span className={styles.pileLabel}>Face-up pile · {faceUpCount} {faceUpCount === 1 ? 'card' : 'cards'}</span>
                <div className={styles.pileCards}>
                  {faceUp.map((card, index) => (
                    <div key={card.id ?? index} className={styles.pileCard} data-card-id={card.id} {...zoom(card)}><CardFace card={card} sleeve={sleeve} size="small" /></div>
                  ))}
                </div>
              </button>
            </div>
          </PanelShell>
        );
      }
      return null;
    }
    default:
      return null;
  }
}

/** Venturing: the dungeons to choose from, as their cards, so the rooms can be read before choosing (#385). */
function DungeonChooser({ title, names, onCommand, peeking, onPeekChange }: { title: string; names: string[]; onCommand(command: Command): void } & PeekProps) {
  const zoom = useHoverZoom();
  return (
    <PanelShell title={title} wide peeking={peeking} onPeekChange={onPeekChange}>
      <div className={styles.dungeons}>
        {names.map((name, index) => {
          const card = dungeonCardByName(name);
          return (
            <button key={name} data-choice type="button" className={styles.dungeonChoice} data-card-id={card.id}
              aria-label={`Venture into ${name}`} onClick={() => onCommand({ type: 'string', value: name })} {...zoom(card)}>
              <CardFace card={card} size="normal" />
              <span className={styles.dungeonName}>
                {index < 10 && <span className={styles.optionKey} aria-hidden="true">{(index + 1) % 10}</span>}
                {name}
              </span>
            </button>
          );
        })}
      </div>
    </PanelShell>
  );
}

/** "Which room next": both rooms with what entering them does, beside the dungeon's card (#385). */
function RoomChooser({ choice, dungeon, onCommand, peeking, onPeekChange }: { choice: RoomChoice; dungeon: Dungeon | null; onCommand(command: Command): void } & PeekProps) {
  const zoom = useHoverZoom();
  const card = dungeon?.card ?? (choice.dungeonName ? dungeonCardByName(choice.dungeonName) : null);
  const from = dungeon?.currentRoom;
  return (
    <PanelShell title={choice.dungeonName ? `Next room in ${choice.dungeonName}` : 'Choose the next room'} wide peeking={peeking} onPeekChange={onPeekChange}>
      <div className={styles.roomChoice}>
        {card && <div className={styles.roomCard} data-card-id={card.id} {...zoom(card)}><CardFace card={card} size="normal" /></div>}
        <div className={styles.options}>
          {from && <p className={styles.panelText}>You leave {from}. Choose where the venture marker goes:</p>}
          {choice.options.map((option, index) => (
            <button key={option.name} data-choice type="button" className={styles.option} onClick={() => onCommand({ type: 'boolean', value: option.value })}>
              <span className={styles.optionKey} aria-hidden="true">{index + 1}</span>
              <span className={styles.roomText}>
                <b>{option.name}</b>
                {option.room && <span><PromptText text={option.room.effect} /></span>}
                {option.room && option.room.leadsTo.length > 0 && <small>Leads to {option.room.leadsTo.join(' or ')}</small>}
                {option.room && option.room.leadsTo.length === 0 && <small>The last room</small>}
              </span>
            </button>
          ))}
        </div>
      </div>
    </PanelShell>
  );
}

/** A player's dungeon laid out room by room: where the venture marker is, and where it can go next. */
export function DungeonViewer({ title, dungeon, onClose }: { title: string; dungeon: Dungeon; onClose(): void }) {
  const keyboard = useChoiceKeyboard();
  const zoom = useHoverZoom();
  return (
    <div ref={keyboard} tabIndex={-1} className={styles.scrim} role="dialog" aria-modal="true" aria-label={title} onClick={onClose}>
      <div className={[styles.panel, styles.panelWide].join(' ')} onClick={(event) => event.stopPropagation()}>
        <header className={styles.panelHead}>
          <h2 className={styles.panelTitle}>{title}</h2>
          <Button data-cancel variant="quiet" size="sm" onClick={onClose}>Close</Button>
        </header>
        <div className={styles.roomChoice}>
          <div className={styles.roomCard} data-card-id={dungeon.card.id} {...zoom(dungeon.card)}><CardFace card={dungeon.card} size="normal" /></div>
          <ol className={[styles.rooms, styles.optionsScroll].join(' ')}>
            {dungeon.rooms.map((room) => (
              <li key={room.name} className={[styles.room, room.current ? styles.roomHere : '', room.next ? styles.roomNext : ''].join(' ')}
                aria-current={room.current ? 'location' : undefined}>
                <span className={styles.roomText}>
                  <b>{room.name}</b>
                  <span><PromptText text={room.effect} /></span>
                  {room.leadsTo.length > 0 && <small>Leads to {room.leadsTo.join(' or ')}</small>}
                </span>
                {room.current && <span className={styles.roomTag}>Venture marker</span>}
                {room.next && <span className={styles.roomTag}>Next</span>}
              </li>
            ))}
          </ol>
        </div>
        {!dungeon.currentRoom && <p className={styles.panelText}>Not in a room yet.</p>}
      </div>
    </div>
  );
}

function PanelShell({ title, children, wide, peeking = false, onPeekChange }: { title: string; children: React.ReactNode; wide?: boolean } & PeekProps) {
  const keyboard = useChoiceKeyboard(!peeking);
  if (peeking) {
    return (
      <div className={styles.peek}>
        <Button variant="decision" onClick={() => onPeekChange?.(false)}>Back to choice</Button>
      </div>
    );
  }
  return (
    <div ref={keyboard} tabIndex={-1} className={styles.scrim} role="dialog" aria-modal="true" aria-label={cleanText(title)}>
      <div className={[styles.panel, wide ? styles.panelWide : styles.panelNarrow].join(' ')}>
        <header className={styles.panelHead}>
          <h2 className={styles.panelTitle}><PromptText text={title} /></h2>
          {onPeekChange && <Button variant="quiet" size="sm" onClick={() => onPeekChange(true)}>See the board</Button>}
        </header>
        {children}
      </div>
    </div>
  );
}

const CHOICE_RENDER_BATCH = 200;

function ChoiceList({ prompt, onCommand, sourceId, view = null, myPlayerId = null, peeking, onPeekChange }: { prompt: Extract<Prompt, { kind: 'chooseChoice' }>; onCommand(command: Command): void; sourceId?: string | null; view?: GameView | null; myPlayerId?: string | null } & PeekProps) {
  const t = useT();
  const hints = useKeyboardHints();
  const choice = prompt.choice;
  const entries = useMemo(() => {
    const keyed = Object.entries(choice.keyChoices ?? {});
    return keyed.length > 0
      ? keyed.map(([key, label]) => ({ value: key, label }))
      : (choice.choices ?? []).map((label) => ({ value: label, label }));
  }, [choice.choices, choice.keyChoices]);
  const sorted = useMemo(() => (
    choice.sortData
      ? [...entries].sort((a, b) => (choice.sortData![a.value] ?? 0) - (choice.sortData![b.value] ?? 0))
      : entries
  ), [entries, choice.sortData]);
  const partitioned = useMemo(
    () => partitionChoices(sorted, choice, view, myPlayerId),
    [sorted, choice, view, myPlayerId],
  );
  const [query, setQuery] = useState('');
  const [showAll, setShowAll] = useState(false);
  const [limit, setLimit] = useState(CHOICE_RENDER_BATCH);
  const [remember, setRemember] = useState(false);
  const needle = query.trim().toLowerCase();
  const searching = needle.length > 0;
  const pool = searching || !partitioned.hasHiddenRest || showAll ? partitioned.all : partitioned.relevant;
  const filtered = useMemo(
    () => (searching
      ? pool.filter((entry) => stripMarkup(entry.label).toLowerCase().includes(needle))
      : pool),
    [pool, searching, needle],
  );
  const visible = filtered.slice(0, limit);
  const title = stripMarkup(choice.message) || prompt.text || 'Choose one';
  const canRemember = !!choice.specialEnabled || /choose replacement effect/i.test(title);
  if (isDungeonChoice(choice)) {
    return <DungeonChooser title={title} names={sorted.map((entry) => entry.value)} onCommand={onCommand} peeking={peeking} onPeekChange={onPeekChange} />;
  }
  const mana = sorted.map((entry) => parseManaColor(entry.label));
  if (mana.length > 0 && mana.every((entry) => entry !== null)) {
    return <ManaPicker title={title} choices={mana} sourceId={sourceId} subMessage={choice.subMessage} peeking={peeking} onPeekChange={onPeekChange}
      onPick={(index) => onCommand({ type: 'string', value: sorted[index].value })}
      onCancel={choice.required ? undefined : () => onCommand({ type: 'string', value: '' })}
      cancelLabel={t('match.mana.skip')} />;
  }
  return (
    <PanelShell title={title} peeking={peeking} onPeekChange={onPeekChange}>
      {choice.subMessage && <p className={styles.panelText}>{stripMarkup(choice.subMessage)}</p>}
      {entries.length > 8 && (
        <input className={styles.search} placeholder="Search" value={query} onChange={(event) => { setQuery(event.target.value); setLimit(CHOICE_RENDER_BATCH); }} aria-label="Search choices" />
      )}
      {partitioned.hasHiddenRest && !searching && (
        <div className={styles.choiceFilterRow}>
          <span className={styles.choiceFilterMeta}>
            {showAll
              ? `Showing all ${partitioned.all.length} options (${partitioned.relevant.length} relevant first)`
              : `Relevant to this match (${partitioned.relevant.length} of ${partitioned.all.length})`}
          </span>
          <Button
            variant="quiet"
            size="sm"
            onClick={() => {
              setShowAll((current) => !current);
              setLimit(CHOICE_RENDER_BATCH);
            }}
          >
            {showAll ? `Show relevant only (${partitioned.relevant.length})` : `Show all (${partitioned.all.length})`}
          </Button>
        </div>
      )}
      <div className={[styles.options, visible.length > 6 || entries.length > 8 ? styles.optionsScroll : ''].join(' ')}>
        {visible.map((entry, index) => (
          <button key={entry.value} data-choice type="button" className={styles.option} onClick={() => onCommand({ type: 'string', value: canRemember && remember ? `#${entry.value}` : entry.value })}>
            {index < 10 && <span className={styles.optionKey} aria-hidden="true">{(index + 1) % 10}</span>}
            <span className={styles.optionBody}>
              <span><PromptText text={stripMarkup(entry.label)} /></span>
              {entry.hints.length > 0 && (
                <small className={styles.optionHint}>{entry.hints.join(' · ')}</small>
              )}
            </span>
          </button>
        ))}
        {filtered.length > visible.length && (
          <Button variant="quiet" size="sm" onClick={() => setLimit((current) => current + CHOICE_RENDER_BATCH)}>
            Show more ({filtered.length - visible.length} left)
          </Button>
        )}
        {filtered.length === 0 && (
          <p className={styles.panelText}>No matching choices.</p>
        )}
      </div>
      {(canRemember || !choice.required) && (
        <footer className={styles.panelFoot}>
          {canRemember && (
            <label className={styles.panelText} style={{ display: 'inline-flex', alignItems: 'center', gap: 8, marginRight: 'auto', cursor: 'pointer' }}>
              <input type="checkbox" checked={remember} onChange={(event) => setRemember(event.target.checked)} />
              <span>{choice.specialText || 'Remember this choice'}</span>
            </label>
          )}
          {!choice.required && (
            <KeyTip keys="Esc / Alt+1">
              <Button data-secondary data-cancel variant="quiet" onClick={() => onCommand({ type: 'string', value: '' })}>Skip{hints && <kbd aria-hidden="true">Alt+1</kbd>}</Button>
            </KeyTip>
          )}
        </footer>
      )}
    </PanelShell>
  );
}

function AmountChooser({ prompt, onCommand, limit, startAtLimit, peeking, onPeekChange }: {
  prompt: Extract<Prompt, { kind: 'amount' }>;
  onCommand(command: Command): void;
  limit: number | null;
  startAtLimit: boolean;
} & PeekProps) {
  const t = useT();
  const hints = useKeyboardHints();
  const max = Math.min(prompt.max, 999);
  // X: the range shown stops at what the player could pay; typing or stepping past it stays possible (mana the
  // client can't count, cost reductions)
  const shown = limit === null ? max : Math.max(prompt.min, Math.min(max, limit));
  const clamp = (next: number) => Math.max(prompt.min, Math.min(max, next));
  const [value, setValue] = useState(() => (startAtLimit && limit !== null ? clamp(limit) : prompt.min));
  return (
    <PanelShell title={prompt.text || 'Choose a number'} peeking={peeking} onPeekChange={onPeekChange}>
      <div className={styles.amount}>
        <Button variant="print" size="lg" onClick={() => setValue((current) => clamp(current - 1))} aria-label="Less" disabled={value <= prompt.min}>−</Button>
        <input
          className={styles.amountValue}
          type="number"
          value={value}
          min={prompt.min}
          max={max}
          onChange={(event) => setValue(clamp(Number(event.target.value)))}
          onKeyDown={(event) => {
            if (event.key === 'Enter' && !event.repeat && !event.nativeEvent.isComposing && !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey) {
              event.preventDefault();
              onCommand({ type: 'integer', value });
            }
          }}
          aria-label="Amount"
        />
        <Button variant="print" size="lg" onClick={() => setValue((current) => clamp(current + 1))} aria-label="More" disabled={value >= max}>+</Button>
      </div>
      {shown - prompt.min <= 20 && shown > prompt.min && (
        <input className={styles.slider} type="range" min={prompt.min} max={shown} value={Math.min(value, shown)} onChange={(event) => setValue(Number(event.target.value))} aria-label="Amount" />
      )}
      {limit !== null && <p className={styles.panelText}>{t('match.amount.mana', { count: limit })}</p>}
      <footer className={styles.panelFoot}>
        <span className={styles.range}>{prompt.min} to {shown}</span>
        {prompt.canCancel && (
          <KeyTip keys="Esc / Alt+1">
            <Button data-secondary data-cancel variant="quiet" onClick={() => onCommand({ type: 'boolean', value: false })}>Cancel{hints && <kbd aria-hidden="true">Alt+1</kbd>}</Button>
          </KeyTip>
        )}
        <Button data-primary variant="decision" size="lg" onClick={() => onCommand({ type: 'integer', value })}>Choose {value}</Button>
      </footer>
    </PanelShell>
  );
}

function MultiAmountChooser({ prompt, onCommand, peeking, onPeekChange }: { prompt: Extract<Prompt, { kind: 'multiAmount' }>; onCommand(command: Command): void } & PeekProps) {
  const hints = useKeyboardHints();
  const [values, setValues] = useState(prompt.items.map((item) => item.defaultValue ?? item.min ?? 0));
  const total = values.reduce((sum, value) => sum + value, 0);
  const valid = total >= prompt.min && total <= prompt.max
    && prompt.items.every((item, index) => values[index] >= (item.min ?? 0) && values[index] <= (item.max ?? Infinity));
  return (
    <PanelShell title={prompt.title ?? (prompt.text || 'Divide')} peeking={peeking} onPeekChange={onPeekChange}>
      {prompt.header && <p className={styles.panelText}>{stripMarkup(prompt.header)}</p>}
      <div className={styles.split}>
        {prompt.items.map((item, index) => (
          <label key={index} className={styles.splitRow}>
            <span>{stripMarkup(item.message)}</span>
            <input
              type="number"
              className={styles.splitValue}
              min={item.min}
              max={item.max}
              value={values[index]}
              onChange={(event) => setValues((current) => current.map((value, i) => (i === index ? Number(event.target.value) : value)))}
            />
          </label>
        ))}
      </div>
      <footer className={styles.panelFoot}>
        <span className={styles.range}>Total {total} · needs {prompt.min === prompt.max ? prompt.min : `${prompt.min} to ${prompt.max}`}</span>
        {prompt.canCancel && (
          <KeyTip keys="Esc / Alt+1">
            <Button data-secondary data-cancel variant="quiet" onClick={() => onCommand({ type: 'boolean', value: false })}>Cancel{hints && <kbd aria-hidden="true">Alt+1</kbd>}</Button>
          </KeyTip>
        )}
        <Button data-primary variant="decision" size="lg" disabled={!valid} onClick={() => onCommand({ type: 'string', value: values.join(' ') })}>Done</Button>
      </footer>
    </PanelShell>
  );
}

/** You won the roll: choose who takes the first turn. */
export function StartingPlayerOverlay({ me, opponents, onChoose }: {
  me: { id: string; name: string };
  opponents: { id: string; name: string }[];
  onChoose(playerId: string): void;
}) {
  const keyboard = useChoiceKeyboard();
  const hints = useKeyboardHints();
  return (
    <div ref={keyboard} tabIndex={-1} className={styles.scrim} role="dialog" aria-modal="true" aria-labelledby="start-title">
      <div className={styles.center}>
        <h2 id="start-title" className={styles.bigTitle}>You choose who starts</h2>
        <p className={styles.subtitle}>The player who goes first skips their first draw.</p>
        <div className={styles.buttons}>
          {opponents.map((opponent, index) => (
            <KeyTip key={opponent.id} keys={index < 10 ? `Alt+${(index + 1) % 10}` : null}>
              <Button data-choice data-secondary variant="print" size="lg" onClick={() => onChoose(opponent.id)}>
                {opponents.length === 1 ? 'Draw first' : `${opponent.name} starts`}
                {hints && index < 10 && <kbd aria-hidden="true">Alt+{(index + 1) % 10}</kbd>}
              </Button>
            </KeyTip>
          ))}
          <Button data-choice data-primary variant="decision" size="xl" onClick={() => onChoose(me.id)}>Play first</Button>
        </div>
      </div>
    </div>
  );
}

const END_TITLE: Record<string, MessageKey> = { won: 'match.end.victory', lost: 'match.end.defeat', draw: 'match.end.draw' };
const END_GAME: Record<string, MessageKey> = { won: 'match.end.wonGame', lost: 'match.end.lostGame', draw: 'match.end.drawGame' };
const END_MATCH: Record<string, MessageKey> = { won: 'match.end.wonMatch', lost: 'match.end.lostMatch', draw: 'match.end.drawMatch' };

/** The end of a game: who won, the match score, opponent deck(s), and where to go next. */
export function GameOverOverlay({ message, endInfo, myName, onLeave, leaveLabel = 'Back to Play', onPlayAgain, onReview, onViewLog, rewards, stamps, opponentDecks }: {
  message: string;
  endInfo: GameEndView | null;
  /** the player's name, to tell from the server's message who won when there is no end-of-game info */
  myName: string | null;
  onLeave(): void;
  leaveLabel?: string;
  onPlayAgain?(): void;
  /** look back over the game: its turning point and mistakes */
  onReview?(): void;
  /** collapse the scrim and open the game log drawer (#483) */
  onViewLog?(): void;
  /** what the game paid, once the server says (B277) */
  rewards?: ReactNode;
  /** victory stamps (B300): yours, and the opponent's in a game against one; the winner's is pressed on the result */
  stamps?: { mine: string | null; theirs: string | null };
  /** fallback map of non-human opponent seat name -> deck name when endInfo has not arrived yet (#416) */
  opponentDecks?: Record<string, string>;
}) {
  const t = useT();
  const paintedArt = usePaintedArt();
  const [inspectingBoard, setInspectingBoard] = useState(false);

  // Escape returns from board inspection back to the result overlay (unless a zone, card sheet, or log is open)
  useEffect(() => {
    if (!inspectingBoard) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.defaultPrevented) return;
      const ui = useMatchUi.getState();
      if (ui.viewer || ui.detail || ui.dungeonOf || ui.logOpen) return;
      event.preventDefault();
      setInspectingBoard(false);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [inspectingBoard]);

  // why a match ended early ("Bob has quit the match.")
  const extra = stripMarkup(endInfo?.additionalInfo);
  const startError = /could(?:n't| not) start/i.test(extra || message || endInfo?.gameInfo || '');
  // a match of several games ends on the match's result; a single game on the game's
  const matchEnd = matchResult(endInfo);
  const progress = matchEnd ? matchProgress(endInfo) : null;
  const challengeWin = !startError && isChallengeVictory(endInfo);
  const result = challengeWin ? 'won' : (matchEnd ?? gameResult(message, endInfo, myName));
  const cleanedGameInfo = stripMarkup(endInfo?.gameInfo);
  const line = startError
    ? (extra || cleanedGameInfo || message)
    : challengeWin && cleanedGameInfo
      ? cleanedGameInfo
      : matchEnd && progress
        ? t(END_MATCH[matchEnd], { wins: progress.wins, losses: progress.losses })
        : result ? t(END_GAME[result]) : cleanedGameInfo || message;
  const stamp = !paintedArt || startError ? null : result === 'won' ? stamps?.mine : result === 'lost' ? stamps?.theirs : null;
  const title = startError
    ? 'Game could not start'
    : challengeWin
      ? t('match.end.challengeVictory')
      : t(result ? END_TITLE[result] : 'match.end.over');

  // opponent AI deck name(s): server-authoritative GameEndView first, client fallback second (#416)
  const serverDecks = Object.entries(endInfo?.opponentDecks ?? {}).filter(([, deck]) => !!deck?.trim());
  const deckEntries = serverDecks.length > 0
    ? serverDecks
    : Object.entries(opponentDecks ?? {}).filter(([, deck]) => !!deck?.trim());
  const deckLine = deckEntries.length === 1
    ? t('match.end.opponentDeck', { deck: deckEntries[0][1] })
    : deckEntries.length > 1
      ? t('match.end.opponentDecks', { decks: deckEntries.map(([player, deck]) => `${player}: ${deck}`).join(' · ') })
      : null;

  if (inspectingBoard) {
    return (
      <aside className={styles.boardBar} aria-label={title}>
        <span className={[styles.boardResult, result === 'won' ? styles.victory : result === 'lost' ? styles.defeat : ''].join(' ')}>
          {title}
        </span>
        <Button variant="decision" size="md" onClick={() => setInspectingBoard(false)}>
          {t('match.end.backToResult')}
        </Button>
        <Button variant="print" size="md" onClick={onLeave}>{leaveLabel}</Button>
      </aside>
    );
  }

  return (
    <div className={[styles.scrim, styles.endScrim].join(' ')} role="dialog" aria-modal="true" aria-labelledby="game-over-title">
      <div className={styles.center}>
        <div className={styles.endHead}>
          <h2 id="game-over-title" className={[styles.endTitle, result === 'won' ? styles.victory : result === 'lost' ? styles.defeat : ''].join(' ')}>
            {title}
          </h2>
          {stamp && <VictoryStamp id={stamp} />}
        </div>
        <p className={styles.subtitle}>{line}</p>
        {deckLine && <p className={styles.opponentDeck}>{deckLine}</p>}
        {extra && !startError && <p className={styles.score}>{extra}</p>}
        {rewards}
        <div className={styles.buttons}>
          <Button variant="quiet" size="lg" icon={<Eye size={20} />} onClick={() => setInspectingBoard(true)}>
            {t('match.end.viewBoard')}
          </Button>
          {onViewLog && (
            <Button
              variant="quiet"
              size="lg"
              icon={<MessageSquare size={20} />}
              onClick={() => {
                setInspectingBoard(true);
                onViewLog();
              }}
            >
              {t('match.end.viewLog')}
            </Button>
          )}
          <Button variant="print" size="lg" onClick={onLeave}>{leaveLabel}</Button>
          {onReview && <Button variant="quiet" size="lg" onClick={onReview}>Review the game</Button>}
          {onPlayAgain && <Button variant="decision" size="xl" onClick={onPlayAgain}>Play again</Button>}
        </div>
      </div>
    </div>
  );
}

/** The winner's stamp, pressed onto the result a moment after it lands; a picture that fails to load just isn't there. */
function VictoryStamp({ id }: { id: string }) {
  const [failed, setFailed] = useState(false);
  if (failed) return null;
  return <img className={styles.victoryStamp} src={stampArt(id)} alt="" aria-hidden="true" draggable={false} onError={() => setFailed(true)} />;
}

/** A zone's cards laid out to read (graveyard, exile, revealed), with optional targeting when opened mid-choice. */
export function ZoneViewer({ title, cards, note, counts, clickable, selected, onPick, onClose }: {
  title: string;
  cards: CardView[];
  note?: string;
  counts?: Record<string, number>;
  clickable?: ReadonlySet<string>;
  selected?: ReadonlySet<string>;
  onPick?(id: string): void;
  onClose(): void;
}) {
  const t = useT();
  const keyboard = useChoiceKeyboard();
  const zoom = useHoverZoom();
  return (
    <div ref={keyboard} tabIndex={-1} className={styles.scrim} role="dialog" aria-modal="true" aria-label={title} onClick={onClose}>
      <div className={styles.panel} onClick={(event) => event.stopPropagation()}>
        <header className={styles.panelHead}>
          <h2 className={styles.panelTitle}>{title}</h2>
          <Button data-cancel variant="quiet" size="sm" onClick={onClose}>Close</Button>
        </header>
        {note && <p className={styles.viewerNote} role="note">{note}</p>}
        {cards.length === 0 ? <p className={styles.panelText}>Empty.</p> : (
          <div className={styles.grid}>
            {cards.map((card) => {
              const id = card.id;
              const copies = id ? (counts?.[id] ?? 1) : 1;
              const isClickable = !!id && !!clickable?.has(id);
              const isSelected = !!id && !!selected?.has(id);
              if (onPick && id && (isClickable || isSelected)) {
                return (
                  <button
                    key={id}
                    data-choice
                    type="button"
                    className={[styles.pick, isClickable ? styles.pickable : styles.unpickable, isSelected ? styles.picked : ''].join(' ')}
                    disabled={!isClickable}
                    aria-pressed={isSelected}
                    data-card-id={id}
                    aria-label={`${card.name}${isSelected ? ', chosen' : ''}`}
                    onClick={() => onPick(id)}
                    {...zoom(card)}
                  >
                    <CardFace card={card} size="normal" />
                    {copies > 1 && <span className={styles.viewerCount} aria-label={t('match.viewer.copies', { count: copies })}>×{copies}</span>}
                  </button>
                );
              }
              return (
                <div key={id} className={styles.pick} data-card-id={id} tabIndex={0} aria-label={card.name} {...zoom(card)}>
                  <CardFace card={card} size="normal" />
                  {copies > 1 && <span className={styles.viewerCount} aria-label={t('match.viewer.copies', { count: copies })}>×{copies}</span>}
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}
