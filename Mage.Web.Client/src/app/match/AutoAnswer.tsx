import * as DropdownMenu from '@radix-ui/react-dropdown-menu';
import { ChevronDown, X } from 'lucide-react';
import {
  alwaysAnswerCommands, answerLabel, autoAnswerKey, isTriggerOrderPrompt, removeRule, removeRuleCommands,
  resetCommand, triggerLabel, triggerOrderCommands, triggerRuleText, type AutoChoice, type AutoRule, type AutoRuleKind,
} from '../../core/game/autoAnswer';
import type { Command } from '../../core/game/interaction';
import type { Prompt } from '../../core/game/prompt';
import { useAutoAnswers } from '../stores/autoAnswers';
import { Button } from '../ui/Button';
import styles from './AutoAnswer.module.css';

const CHOICE_TEXT: Record<AutoChoice, string> = {
  yes: 'Always yes',
  no: 'Always no',
  first: 'Stack first (resolves last)',
  last: 'Stack last (resolves first)',
};

function send(onCommand: (command: Command) => void, commands: Command[]) {
  // the standing answer goes first, so the server has it before the answer that moves the game on
  for (const command of commands) onCommand(command);
}

/** "Always yes / Always no" for a yes/no question the server lets the player automate. */
export function AlwaysAnswerMenu({ gameId, prompt, onCommand }: { gameId: string; prompt: Prompt; onCommand(command: Command): void }) {
  const remember = useAutoAnswers((state) => state.remember);
  const key = autoAnswerKey(prompt);
  if (!key || prompt.kind !== 'ask') return null;
  const choose = (yes: boolean) => {
    remember({ gameId, kind: 'answer', key, label: answerLabel(key), choice: yes ? 'yes' : 'no' });
    send(onCommand, alwaysAnswerCommands(key, yes));
  };
  return (
    <DropdownMenu.Root>
      <DropdownMenu.Trigger asChild>
        <Button variant="quiet" size="md" icon={<ChevronDown size={16} />}>Always…</Button>
      </DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        <DropdownMenu.Content className={styles.menu} side="top" align="end" sideOffset={8}>
          <DropdownMenu.Label className={styles.menuLabel}>For the rest of this game</DropdownMenu.Label>
          <DropdownMenu.Item className={styles.menuItem} onSelect={() => choose(true)}>Always answer “{prompt.yesLabel}”</DropdownMenu.Item>
          <DropdownMenu.Item className={styles.menuItem} onSelect={() => choose(false)}>Always answer “{prompt.noLabel}”</DropdownMenu.Item>
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}

/** Trigger order shortcuts under the trigger picker: let the game order them, or fix a trigger's place for good. */
export function TriggerOrderOptions({ gameId, prompt, onCommand }: { gameId: string; prompt: Prompt; onCommand(command: Command): void }) {
  const remember = useAutoAnswers((state) => state.remember);
  const setAutoOrdering = useAutoAnswers((state) => state.setAutoOrdering);
  if (!isTriggerOrderPrompt(prompt)) return null;
  const triggers = Object.values(prompt.cards ?? {}).filter((card) => card.id && prompt.targets.includes(card.id));
  const place = (id: string, key: string, label: string, where: 'first' | 'last') => {
    remember({ gameId, kind: 'trigger', key, label, choice: where });
    send(onCommand, triggerOrderCommands(id, where));
  };
  return (
    <div className={styles.triggerOptions}>
      <DropdownMenu.Root>
        <DropdownMenu.Trigger asChild>
          <Button variant="quiet" size="md" icon={<ChevronDown size={16} />}>Always…</Button>
        </DropdownMenu.Trigger>
        <DropdownMenu.Portal>
          <DropdownMenu.Content className={styles.menu} side="top" align="end" sideOffset={8}>
            <DropdownMenu.Label className={styles.menuLabel}>For the rest of this game</DropdownMenu.Label>
            {triggers.map((card, index) => {
              const label = triggerLabel(card);
              const key = triggerRuleText(card) || card.id!;
              return (
                <DropdownMenu.Group key={card.id}>
                  {index > 0 && <DropdownMenu.Separator className={styles.menuRule} />}
                  <DropdownMenu.Label className={styles.menuTrigger}>{label}</DropdownMenu.Label>
                  <DropdownMenu.Item className={styles.menuItem} onSelect={() => place(card.id!, key, label, 'first')}>Always put on stack first (resolves last)</DropdownMenu.Item>
                  <DropdownMenu.Item className={styles.menuItem} onSelect={() => place(card.id!, key, label, 'last')}>Always put on stack last (resolves first)</DropdownMenu.Item>
                </DropdownMenu.Group>
              );
            })}
          </DropdownMenu.Content>
        </DropdownMenu.Portal>
      </DropdownMenu.Root>
      <Button
        variant="print"
        size="md"
        // useAutoOrder answers this question and the rest of the batch
        onClick={() => setAutoOrdering(gameId, true)}
      >
        Order automatically
      </Button>
    </div>
  );
}

/**
 * In-match pill showing standing "Always yes/no/first/last" rules for this game, so players can turn off
 * an individual rule or clear all of them mid-game without digging into Settings.
 */
export function ActiveAutoAnswers({ gameId, onCommand }: { gameId: string; onCommand(command: Command): void }) {
  const allRules = useAutoAnswers((state) => state.rules);
  const forgetOne = useAutoAnswers((state) => state.forgetOne);
  const forget = useAutoAnswers((state) => state.forget);
  const rules = allRules.filter((rule) => rule.gameId === gameId);
  if (rules.length === 0) return null;

  const turnOff = (rule: AutoRule) => {
    const remaining = removeRule(rules, gameId, rule.kind, rule.label);
    forgetOne(gameId, rule.kind, rule.label);
    send(onCommand, removeRuleCommands(remaining, rule.kind));
  };

  const resetAll = () => {
    const kinds = new Set<AutoRuleKind>(rules.map((rule) => rule.kind));
    for (const kind of kinds) {
      forget(gameId, kind);
      onCommand(resetCommand(kind));
    }
  };

  return (
    <DropdownMenu.Root>
      <DropdownMenu.Trigger asChild>
        <button type="button" className={styles.activePill} aria-label={`Manage ${rules.length} active auto-answers`}>
          {rules.length === 1 ? '1 auto-answer' : `${rules.length} auto-answers`}
          <ChevronDown size={14} aria-hidden="true" />
        </button>
      </DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        <DropdownMenu.Content className={styles.menu} side="top" align="end" sideOffset={8}>
          <DropdownMenu.Label className={styles.menuLabel}>Active auto-answers (click to turn off)</DropdownMenu.Label>
          {rules.map((rule) => (
            <DropdownMenu.Item
              key={`${rule.kind}:${rule.label}`}
              className={styles.activeRow}
              onSelect={() => turnOff(rule)}
            >
              <span className={styles.activeText}>
                <span className={styles.activeChoice}>{CHOICE_TEXT[rule.choice]}</span>
                <span className={styles.activeLabel}>{rule.label}</span>
              </span>
              <X size={14} className={styles.activeRemove} aria-hidden="true" />
            </DropdownMenu.Item>
          ))}
          <DropdownMenu.Separator className={styles.menuRule} />
          <DropdownMenu.Item className={styles.menuItem} onSelect={resetAll}>
            Reset all auto-answers
          </DropdownMenu.Item>
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}
