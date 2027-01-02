import { isManaSymbol, manaClass } from './mana';
import { cleanText } from './text';

/**
 * Server text with its mana symbols drawn ("Pay {G}{1}") and internal object ids ("[32a]") removed.
 * Non-mana placeholders such as `{this}` or unknown tokens stay readable text instead of rendering as
 * empty mana-font grey circles. Expects text already stripped of markup. Text segments are wrapped in
 * spans so DOM mutations from browser extensions or translators cannot break React reconciliation.
 */
export function PromptText({ text, preserveSpaces = false, cardName }: { text: string; preserveSpaces?: boolean; cardName?: string }) {
  const clean = cleanText(text, !preserveSpaces);
  const parts = clean.split(/(\{[^}]+\})/g).filter(Boolean);
  return (
    <>
      {parts.map((part, index) => {
        const symbol = /^\{([^}]+)\}$/.exec(part)?.[1];
        if (!symbol) return <span key={index}>{part}</span>;
        if (symbol.toLowerCase() === 'this') {
          return <span key={index}>{cardName || 'this card'}</span>;
        }
        if (!isManaSymbol(symbol)) {
          return <span key={index}>{part}</span>;
        }
        return <i key={index} className={`ms ms-cost ms-${manaClass(symbol)}`} role="img" aria-label={symbol} style={{ fontSize: '0.85em', margin: '0 0.08em' }} />;
      })}
    </>
  );
}
