import * as DropdownMenu from '@radix-ui/react-dropdown-menu';
import { ChevronsRight, ChevronUp } from 'lucide-react';
import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import type { Command, Interaction, PromptButton } from '../../core/game/interaction';
import type { CardView, PlayerAction } from '../../protocol/generated/views';
import { useT } from '../i18n';
import { isEditableEventTarget } from '../ui/keys';
import { Button } from '../ui/Button';
import { CardFace } from '../ui/CardFace';
import { KeyTip } from '../ui/KeyTip';
import { PromptText } from '../ui/PromptText';
import './matchMessages';
import { useMatchUi } from './matchUi';
import { ignoreMatchKey, keyboardFocusedControl, matchKeysBlocked, promptKey } from './keyboard';
import { useKeyboardHints } from './useKeyboardHints';
import styles from './ActionCluster.module.css';

export interface ActionClusterProps {
  interaction: Interaction;
  awaiting: boolean;
  status: string | null;
  canAct: boolean;
  /** server offers a special action (e.g. turning a face-down creature up) */
  special: boolean;
  holdingPriority: boolean;
  /** the server kept an undo point for the player's last mana taps (mana floating, nothing cast since) */
  undoable?: boolean;
  /** the client is answering for the player (nothing to do): show that instead of a button to press */
  autoPassing?: boolean;
  /** more ways to answer, beside the secondary buttons (e.g. "Always…") */
  extra?: ReactNode;
  /** Arena's full control: stop at every step, never pass for the player */
  fullControl?: boolean;
  onFullControl?(on: boolean): void;
  /** Arena's pass turn (">>"): every priority passed until this turn ends */
  passTurn?: boolean;
  onPassTurn?(on: boolean): void;
  /** the last answer got no reaction from the server in time */
  stalled?: boolean;
  onResend?(): void;
  onResync?(): void;
  /** the player conceded and the server hasn't ended the game yet; waitingOn: who holds priority meanwhile */
  conceding?: { waitingOn: string | null } | null;
  /** why the answer about to be sent may be refused (blocks that break a requirement): pressing again sends it */
  warning?: string | null;
  /** the cards the question is about (an effect looked at them just before asking), shown with it */
  cards?: CardView[] | null;
  onCommand(command: Command): void;
}

const PASS_AHEAD: { label: string; action: PlayerAction; key: string }[] = [
  { label: 'Pass to end of turn', action: 'PASS_PRIORITY_UNTIL_TURN_END_STEP', key: 'F4' },
  { label: 'Pass to next turn', action: 'PASS_PRIORITY_UNTIL_NEXT_TURN', key: 'F5' },
  { label: 'Pass to my next turn', action: 'PASS_PRIORITY_UNTIL_MY_NEXT_TURN', key: 'F9' },
  { label: 'Resolve the stack', action: 'PASS_PRIORITY_UNTIL_STACK_RESOLVED', key: 'F10' },
];

/** A secondary button's keys for its tooltip: its own shortcut (Ctrl+Z, Esc for Cancel) and its Alt number. */
function secondaryKeys(button: PromptButton, index: number, isCancel: boolean): string | null {
  const keys = [button.shortcut && button.shortcut !== 'Space' ? button.shortcut : null, isCancel ? 'Esc' : null, index < 10 ? `Alt+${(index + 1) % 10}` : null];
  return keys.filter(Boolean).join(' / ') || null;
}

const UNDO: PromptButton = { label: 'Undo tap', command: { type: 'action', action: 'UNDO' }, tone: 'secondary', shortcut: 'Ctrl+Z' };
/** How long Space must stay down before hold-to-pass engages (so quick taps never double-pass). */
const HOLD_SPACE_MS = 280;
/** Beat between consecutive priority passes while holding Space. */
const HOLD_PASS_BEAT_MS = 120;

/** The decision corner: what the game is asking, and the one big button that answers it. */
export function ActionCluster({
  interaction, awaiting, status, canAct, special, holdingPriority, undoable = false, autoPassing = false, fullControl = false, onFullControl,
  passTurn = false, onPassTurn, extra,
  stalled = false, onResend, onResync, conceding = null, warning = null, cards = null, onCommand,
}: ActionClusterProps) {
  const t = useT();
  const openViewer = useMatchUi((state) => state.openViewer);
  const setZoom = useMatchUi((state) => state.setZoom);
  const main = interaction.mainButton;
  const primaryShortcut = interaction.mode !== 'question' || main?.shortcut === 'Space';
  const hints = useKeyboardHints();
  // Never undo while paying: Cancel rolls back the half-cast spell and its mana taps (#55).
  const undo = undoable && interaction.mode === 'priority' && canAct ? UNDO : null;
  const secondary = useMemo(() => {
    const buttons = [...interaction.secondaryButtons];
    if (special && interaction.mode === 'priority') {
      buttons.unshift({ label: 'Special action', command: { type: 'string', value: 'special' }, tone: 'secondary' });
    }
    if (undo) buttons.unshift(undo);
    return buttons;
  }, [interaction.secondaryButtons, interaction.mode, special, undo]);
  const cancel = secondary.find((button) => button.label === 'Cancel');
  const [holdingSpace, setHoldingSpace] = useState(false);
  const modeRef = useRef(interaction.mode);
  useEffect(() => {
    modeRef.current = interaction.mode;
  }, [interaction.mode]);

  // Holding Space keeps passing priority until released (never auto-answers questions, targets, or combat).
  useEffect(() => {
    if (!canAct) return;
    let holdTimer: ReturnType<typeof setTimeout> | null = null;
    let armed = false;

    const isBareSpace = (event: KeyboardEvent) =>
      (event.code === 'Space' || event.key === ' ') && !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey;

    const release = () => {
      armed = false;
      if (holdTimer) {
        clearTimeout(holdTimer);
        holdTimer = null;
      }
      setHoldingSpace(false);
    };

    function onDown(event: KeyboardEvent) {
      if (!isBareSpace(event)) {
        if (armed) release();
        return;
      }
      if (event.repeat) {
        if (armed) {
          event.preventDefault();
          event.stopPropagation();
        }
        return;
      }
      if (event.defaultPrevented || event.isComposing || isEditableEventTarget(event.target) || matchKeysBlocked() || keyboardFocusedControl(event.target)) return;
      if (modeRef.current !== 'priority' && modeRef.current !== 'waiting') return;
      armed = true;
      if (modeRef.current === 'waiting') event.preventDefault();
      holdTimer = setTimeout(() => {
        holdTimer = null;
        if (!armed || matchKeysBlocked()) {
          release();
          return;
        }
        setHoldingSpace(true);
      }, HOLD_SPACE_MS);
    }

    function onUp(event: KeyboardEvent) {
      if (event.code === 'Space' || event.key === ' ') release();
    }

    function onVisibility() {
      if (document.hidden) release();
    }

    window.addEventListener('keydown', onDown, true);
    window.addEventListener('keyup', onUp, true);
    window.addEventListener('blur', release);
    document.addEventListener('visibilitychange', onVisibility);
    return () => {
      release();
      window.removeEventListener('keydown', onDown, true);
      window.removeEventListener('keyup', onUp, true);
      window.removeEventListener('blur', release);
      document.removeEventListener('visibilitychange', onVisibility);
    };
  }, [canAct]);

  useEffect(() => {
    if (!holdingSpace || !canAct || awaiting || autoPassing) return;
    if (interaction.mode !== 'priority' || !main || matchKeysBlocked()) return;
    const timer = setTimeout(() => {
      if (!matchKeysBlocked()) onCommand(main.command);
    }, HOLD_PASS_BEAT_MS);
    return () => clearTimeout(timer);
  }, [holdingSpace, canAct, awaiting, autoPassing, interaction.mode, interaction.prompt, main, onCommand]);

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if (ignoreMatchKey(event) || matchKeysBlocked() || !canAct) return;
      const key = promptKey(event);
      // a button the keyboard reached keeps Space and Enter; one that was only clicked doesn't
      const focusedControl = keyboardFocusedControl(event.target);
      let command: Command | undefined;
      if (key === 'primary' && primaryShortcut && !focusedControl && !awaiting && !autoPassing) {
        command = main?.command;
      } else if (key && typeof key === 'object' && interaction.mode !== 'waiting') {
        const button = secondary[key.secondary];
        if (!awaiting || (interaction.mode === 'payMana' && button === cancel)) command = button?.command;
      } else if (key === 'cancel' && (!awaiting || interaction.mode === 'payMana')) {
        command = cancel?.command;
      } else if (onPassTurn && event.key === 'Enter' && event.shiftKey && !event.altKey && !event.ctrlKey && !event.metaKey) {
        // Shift+Enter, as on Arena: pass the turn, or take it back
        event.preventDefault();
        event.stopPropagation();
        onPassTurn(!passTurn);
        return;
      } else if (undo && !awaiting && (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && event.key.toLowerCase() === 'z') {
        command = undo.command;
      } else if (!event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey && (interaction.mode === 'priority' || interaction.mode === 'waiting')) {
        const ahead = PASS_AHEAD.find((item) => item.key === event.key);
        if (ahead) command = { type: 'action', action: ahead.action };
      }
      // Reserved Alt shortcuts must not fall through to a focused button's native activation.
      if (command || (key && typeof key === 'object')) {
        event.preventDefault();
        event.stopPropagation();
        if (command) onCommand(command);
      }
    }
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [main, primaryShortcut, secondary, cancel, undo, awaiting, autoPassing, canAct, interaction.mode, onCommand, passTurn, onPassTurn]);

  // Ctrl+Shift on its own, as on Arena, locks full control on or off (released without any other key in between)
  useEffect(() => {
    if (!canAct || !onFullControl) return;
    let armed = false;
    const isModifier = (event: KeyboardEvent) => event.key === 'Control' || event.key === 'Shift';
    function onDown(event: KeyboardEvent) {
      armed = !ignoreMatchKey(event) && !matchKeysBlocked() && isModifier(event) && event.ctrlKey && event.shiftKey && !event.altKey && !event.metaKey;
    }
    function onUp(event: KeyboardEvent) {
      if (!armed || !isModifier(event)) return;
      armed = false;
      if (!isEditableEventTarget(event.target) && !matchKeysBlocked()) onFullControl!(!fullControl);
    }
    const disarm = () => { armed = false; };
    window.addEventListener('keydown', onDown);
    window.addEventListener('keyup', onUp);
    window.addEventListener('blur', disarm);
    return () => {
      window.removeEventListener('keydown', onDown);
      window.removeEventListener('keyup', onUp);
      window.removeEventListener('blur', disarm);
    };
  }, [canAct, fullControl, onFullControl]);

  // the answered prompt stays up while the server works (see the session's hold), so nothing blinks between decisions
  const deciding = interaction.mode !== 'waiting';
  // every decision is asked here, next to its buttons, so the question never covers the cards it is about
  const headline = deciding ? interaction.headline : status ?? interaction.headline;
  const passAhead = canAct && (interaction.mode === 'priority' || interaction.mode === 'waiting');

  return (
    <section className={styles.cluster} aria-label="Your decision" aria-live="polite" data-pad data-turn>
      {headline && <p className={[styles.headline, deciding ? styles.deciding : ''].join(' ')}><PromptText text={headline} /></p>}
      {fullControl && canAct && (
        <KeyTip keys="Ctrl+Shift" label="Turn full control off">
          <button type="button" className={styles.fullControl} onClick={() => onFullControl?.(false)}>
            Full control
          </button>
        </KeyTip>
      )}
      {holdingSpace && canAct && (
        <p className={styles.holdPass} role="status">
          {t('match.holdSpace.active')}
        </p>
      )}
      {conceding && (
        <p className={styles.conceding} role="status">
          {conceding.waitingOn ? t('match.conceding.waiting', { name: conceding.waitingOn }) : t('match.conceding')}
        </p>
      )}
      {warning && deciding && <p className={styles.warning} role="alert">{warning}</p>}
      {cards && cards.length > 0 && deciding && (
        <button
          type="button"
          className={styles.cards}
          onClick={() => openViewer({ title: t('match.ask.cards', { count: cards.length }), cards })}
          aria-label={`${t('match.ask.cards', { count: cards.length })}. ${t('match.ask.open')}`}
        >
          {cards.map((card, index) => (
            <span
              key={card.id ?? index}
              className={styles.cardThumb}
              data-card-id={card.id}
              onPointerEnter={(event) => {
                if (event.pointerType !== 'touch') setZoom({ card, x: event.clientX, y: event.clientY, anchor: event.currentTarget });
              }}
              onPointerLeave={() => setZoom(null)}
            >
              <CardFace card={card} size="small" />
            </span>
          ))}
        </button>
      )}
      {stalled && canAct && !conceding && (
        <div className={styles.stalled} role="alert">
          <p>The server hasn't answered.</p>
          <div className={styles.stalledButtons}>
            {onResend && <Button variant="quiet" size="md" onClick={onResend}>Send again</Button>}
            {onResync && <Button variant="print" size="md" onClick={onResync}>Refresh board</Button>}
          </div>
        </div>
      )}
      {(secondary.length > 0 || extra) && deciding && (
        <div className={styles.secondary}>
          {extra}
          {secondary.map((button, index) => (
            <KeyTip key={button.label} keys={secondaryKeys(button, index, button === cancel)}>
              <Button
                variant={button.tone === 'danger' ? 'danger' : button.tone === 'attack' ? 'print' : 'print'}
                size="md"
                aria-keyshortcuts={index < 10 ? `Alt+${(index + 1) % 10}${index === 0 ? ' Alt+Enter' : ''}` : undefined}
                onKeyDown={(event) => {
                  if (event.repeat && (event.key === 'Enter' || event.key === ' ')) event.preventDefault();
                }}
                onClick={() => onCommand(button.command)}
                className={button.tone === 'attack' ? styles.attack : undefined}
              >
                {button.label}
                {hints && index < 10 && <kbd aria-hidden="true">Alt+{(index + 1) % 10}</kbd>}
              </Button>
            </KeyTip>
          ))}
        </div>
      )}
      <div className={styles.mainRow}>
        {passAhead && (
          <DropdownMenu.Root>
            <KeyTip keys={PASS_AHEAD.map((item) => item.key).join(' / ')} label="Pass ahead">
              <DropdownMenu.Trigger className={styles.ahead} aria-label="Pass ahead">
                <ChevronUp size={20} />
              </DropdownMenu.Trigger>
            </KeyTip>
            <DropdownMenu.Portal>
              <DropdownMenu.Content className={styles.menu} side="top" align="end" sideOffset={8}>
                {PASS_AHEAD.map((item) => (
                  <DropdownMenu.Item key={item.action} className={styles.menuItem} onSelect={() => onCommand({ type: 'action', action: item.action })}>
                    {item.label}<kbd>{item.key}</kbd>
                  </DropdownMenu.Item>
                ))}
                <DropdownMenu.Separator className={styles.menuRule} />
                <DropdownMenu.CheckboxItem
                  className={styles.menuItem}
                  checked={holdingPriority}
                  onCheckedChange={(on) => onCommand({ type: 'action', action: on ? 'HOLD_PRIORITY' : 'UNHOLD_PRIORITY' })}
                >
                  Hold priority after casting
                  <kbd>{holdingPriority ? 'On' : 'Off'}</kbd>
                </DropdownMenu.CheckboxItem>
                {onFullControl && (
                  <DropdownMenu.CheckboxItem
                    className={styles.menuItem}
                    checked={fullControl}
                    onCheckedChange={(on) => onFullControl(on)}
                  >
                    Full control: stop at every step
                    <kbd>Ctrl+Shift</kbd>
                  </DropdownMenu.CheckboxItem>
                )}
              </DropdownMenu.Content>
            </DropdownMenu.Portal>
          </DropdownMenu.Root>
        )}
        {autoPassing ? (
          <div className={[styles.waiting, styles.passing].join(' ')} role="status">Passing</div>
        ) : main && deciding ? (
          <KeyTip keys={primaryShortcut ? t('match.shortcuts.primaryKeys') : null}>
            <Button
              variant="decision"
              size="xl"
              className={[styles.main, awaiting ? styles.sending : ''].join(' ')}
              // while the last answer is on its way a click can't be taken (one answer per question): show it
              aria-keyshortcuts={primaryShortcut ? 'Space Enter' : undefined}
              aria-disabled={awaiting || undefined}
              onKeyDown={(event) => {
                if (event.repeat && (event.key === 'Enter' || event.key === ' ')) event.preventDefault();
              }}
              onClick={() => onCommand(main.command)}
            >
              {main.label}
              {hints && primaryShortcut && <kbd aria-hidden="true">{t('match.shortcuts.primaryKeys')}</kbd>}
            </Button>
          </KeyTip>
        ) : deciding ? null : (
          <div className={[styles.waiting, holdingSpace ? styles.holdingSpace : ''].join(' ')}>{awaiting ? 'Sending…' : 'Waiting'}</div>
        )}
        {onPassTurn && canAct && (
          <KeyTip keys="Shift+Enter" label={passTurn ? 'Passing this turn: click to stop' : 'Pass turn: skip to the end of this turn'}>
            <button
              type="button"
              className={[styles.passTurn, passTurn ? styles.passTurnOn : ''].join(' ')}
              aria-pressed={passTurn}
              aria-keyshortcuts="Shift+Enter"
              aria-label="Pass turn"
              onClick={() => onPassTurn(!passTurn)}
            >
              <ChevronsRight size={30} strokeWidth={2.75} aria-hidden="true" />
            </button>
          </KeyTip>
        )}
      </div>
    </section>
  );
}
