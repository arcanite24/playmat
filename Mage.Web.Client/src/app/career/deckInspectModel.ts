import type { DeckCardInfo } from '../../core/decks/types';

/** Detects Commander/Brawl decks where the commander sits in the sideboard. */
export function isCommanderDeck(mainCount: number, sideCount: number): boolean {
  return sideCount > 0 && sideCount <= 2 && (mainCount === 99 || mainCount === 98 || mainCount === 59 || mainCount === 58);
}

function formatLine(entry: DeckCardInfo): string {
  const printing = entry.setCode && entry.cardNumber ? ` (${entry.setCode.toUpperCase()}) ${entry.cardNumber}` : '';
  return `${entry.amount} ${entry.cardName}${printing}`;
}

/** Formats a deck for clipboard copy, putting commanders in their own section when detected. */
export function formatInspectDeckText(main: DeckCardInfo[], sideboard: DeckCardInfo[], commander: boolean): string {
  const sections: string[] = [];
  if (commander && sideboard.length > 0) {
    sections.push(['Commander', ...sideboard.map(formatLine)].join('\n'));
  }
  sections.push(['Deck', ...main.map(formatLine)].join('\n'));
  if (!commander && sideboard.length > 0) {
    sections.push(['Sideboard', ...sideboard.map(formatLine)].join('\n'));
  }
  return `${sections.join('\n\n')}\n`;
}
