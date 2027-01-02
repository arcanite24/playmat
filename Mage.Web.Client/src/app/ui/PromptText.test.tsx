// @vitest-environment happy-dom
import { render } from '@testing-library/react';
import { describe, expect, test } from 'vitest';
import { isManaSymbol } from './mana';
import { PromptText } from './PromptText';
import { TermText } from './TermText';

describe('PromptText and mana symbols (#708)', () => {
  test('recognizes valid mana symbols and rejects non-mana placeholders', () => {
    for (const sym of ['W', 'U', 'B', 'R', 'G', 'C', '0', '1', '12', 'X', 'T', 'Q', 'W/U', '2/G', 'R/P', 'W/U/P', 'S', 'E']) {
      expect(isManaSymbol(sym)).toBe(true);
    }
    for (const sym of ['this', 'card', 'source', 'target', 'CARDNAME', 'player name']) {
      expect(isManaSymbol(sym)).toBe(false);
    }
  });

  test('does not render {this} or unknown placeholders as grey mana-font circles', () => {
    const { container } = render(<PromptText text="{this} deals 3 damage for {1}{R}." />);
    expect(container.querySelectorAll('.ms-cost')).toHaveLength(2);
    expect(container.textContent).toContain('this card deals 3 damage for');
    expect(container.querySelector('.ms-this')).toBeNull();

    const named = render(<PromptText text="{this} enters tapped. Unknown {CARDNAME}." cardName="Sol Ring" />);
    expect(named.container.querySelectorAll('.ms-cost')).toHaveLength(0);
    expect(named.container.textContent).toBe('Sol Ring enters tapped. Unknown {CARDNAME}.');
  });

  test('TermText substitutes {this} with card name instead of rendering a grey circle', () => {
    const { container } = render(
      <TermText text="Flying. {this} deals 2 damage for {R}." card={{ name: 'Dragon Whelp' }} />,
    );
    expect(container.querySelectorAll('.ms-cost')).toHaveLength(1);
    expect(container.querySelector('.ms-this')).toBeNull();
    expect(container.textContent).toContain('Dragon Whelp deals 2 damage');
  });
});
