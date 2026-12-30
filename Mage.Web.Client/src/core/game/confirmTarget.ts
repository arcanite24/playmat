import type { GameView } from '../../protocol/generated/views';
import type { Interaction } from './interaction';
import { defenderChoice } from './multiplayer';

/**
 * Whether a tap on `id` picks a target that the server would lock in at once, so it can be confirmed first. A target
 * already chosen is taken back, not picked. Whom an attacker attacks and which attacker is blocked can be changed
 * until combat is confirmed, the order of triggers isn't a target, and the choices before the game have their own overlays.
 */
export function confirmsTarget(interaction: Interaction, view: GameView | null | undefined, id: string): boolean {
  const { mode, prompt } = interaction;
  if (mode !== 'target' || prompt?.kind !== 'target' || !view?.step) return false;
  if (!prompt.targets.includes(id) || prompt.chosen.includes(id)) return false;
  if (prompt.options.queryType === 'PICK_ABILITY' || /attacker to block/i.test(prompt.text)) return false;
  return !defenderChoice(prompt, view);
}

/** What a target is called: a player, or a card on the battlefield, the stack or in hand. */
export function targetName(view: GameView | null | undefined, id: string): string | null {
  for (const player of view?.players ?? []) {
    if (player.playerId === id) return player.name ?? null;
    const permanent = player.battlefield?.[id];
    if (permanent) return permanent.displayName || permanent.name || null;
  }
  const card = view?.stack?.[id] ?? view?.myHand?.[id];
  return card ? card.displayName || card.name || null : null;
}

/** The question with a target picked but not sent yet: it shows as chosen, and the main button sends it. */
export function withPickedTarget(interaction: Interaction, view: GameView | null | undefined, id: string): Interaction {
  const name = targetName(view, id);
  return {
    ...interaction,
    headline: name ? `Target ${name}?` : 'Use this target?',
    selected: new Set([...interaction.selected, id]),
    mainButton: { label: 'Confirm target', command: { type: 'uuid', id }, tone: 'primary', shortcut: 'Space' },
    // taking back an earlier target waits until this one is confirmed or let go
    secondaryButtons: interaction.secondaryButtons.filter((button) => button.shortcut !== 'Ctrl+Z'),
  };
}
