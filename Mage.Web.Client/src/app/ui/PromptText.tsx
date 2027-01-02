import { manaClass } from './mana';
import { cleanText } from './text';

/**
 * Server text with its mana symbols drawn ("Pay {G}{1}") and internal object ids ("[32a]") removed.
 * Expects text already stripped of markup. Text segments are wrapped in spans so DOM mutations from browser
 * extensions or translators cannot break React reconciliation of adjacent text nodes.
 */
export function PromptText({ text, preserveSpaces = false }: { text: string; preserveSpaces?: boolean }) {
  const clean = cleanText(text, !preserveSpaces);
  const parts = clean.split(/(\{[^}]+\})/g).filter(Boolean);
  return (
    <>
      {parts.map((part, index) => {
        const symbol = /^\{([^}]+)\}$/.exec(part)?.[1];
        if (!symbol) return <span key={index}>{part}</span>;
        return <i key={index} className={`ms ms-cost ms-${manaClass(symbol)}`} role="img" aria-label={symbol} style={{ fontSize: '0.85em', margin: '0 0.08em' }} />;
      })}
    </>
  );
}
