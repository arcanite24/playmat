import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { DeckCardInfo } from '../../core/decks/types';
import type { CardView } from '../../protocol/generated/views';
import { api } from '../connection';
import { useCardInfoStore } from '../decks/cardInfo';
import { registerMessages } from '../i18n';
import careerMessages from '../i18n/en/career';
import { formatInspectDeckText, isCommanderDeck } from './deckInspectModel';
import { DeckInspectView } from './DeckInspectView';

registerMessages(careerMessages);

function makeCard(overrides: Partial<CardView> & { name: string }): CardView {
  return {
    name: overrides.name,
    expansionSetCode: overrides.expansionSetCode ?? 'TST',
    cardNumber: overrides.cardNumber ?? '1',
    manaValue: overrides.manaValue ?? 2,
    manaCostLeftStr: overrides.manaCostLeftStr ?? ['{1}', '{R}'],
    cardTypes: overrides.cardTypes ?? ['CREATURE'],
    superTypes: overrides.superTypes ?? [],
    subTypes: overrides.subTypes ?? [],
    rules: overrides.rules ?? [],
    power: overrides.power,
    toughness: overrides.toughness,
    loyalty: overrides.loyalty,
    color: overrides.color ?? { red: true },
    transformable: overrides.transformable,
    secondCardFace: overrides.secondCardFace,
  };
}

const JETMIR = makeCard({
  name: 'Jetmir, Nexus of Revels',
  expansionSetCode: 'SNC',
  cardNumber: '193',
  manaValue: 4,
  manaCostLeftStr: ['{1}', '{R}', '{G}', '{W}'],
  superTypes: ['LEGENDARY'],
  cardTypes: ['CREATURE'],
  subTypes: ['CAT', 'DEMON'],
  rules: ['Creatures you control get +1/+0 and have vigilance as long as you control three or more creatures.'],
  power: '5',
  toughness: '4',
  color: { white: true, red: true, green: true },
});

const FABLE = makeCard({
  name: 'Fable of the Mirror-Breaker',
  expansionSetCode: 'NEO',
  cardNumber: '141',
  manaValue: 3,
  manaCostLeftStr: ['{2}', '{R}'],
  cardTypes: ['ENCHANTMENT'],
  rules: ['Create a 2/2 red Goblin Shaman creature token.'],
  transformable: true,
  secondCardFace: makeCard({
    name: 'Reflection of Kiki-Jiki',
    expansionSetCode: 'NEO',
    cardNumber: '141',
    cardTypes: ['ENCHANTMENT', 'CREATURE'],
    subTypes: ['GOBLIN', 'SHAMAN'],
    rules: ['Create a token that is a copy of another target nonlegendary creature you control.'],
    power: '2',
    toughness: '2',
  }),
});

const BOLT = makeCard({
  name: 'Lightning Bolt',
  expansionSetCode: 'M10',
  cardNumber: '146',
  manaValue: 1,
  manaCostLeftStr: ['{R}'],
  cardTypes: ['INSTANT'],
  rules: ['Lightning Bolt deals 3 damage to any target.'],
});

const FOREST = makeCard({
  name: 'Forest',
  expansionSetCode: 'TST',
  cardNumber: '250',
  manaValue: 0,
  manaCostLeftStr: [],
  superTypes: ['BASIC'],
  cardTypes: ['LAND'],
  subTypes: ['FOREST'],
  color: {},
});

const CATALOG = new Map<string, CardView>([
  ['jetmir, nexus of revels', JETMIR],
  ['fable of the mirror-breaker', FABLE],
  ['lightning bolt', BOLT],
  ['forest', FOREST],
]);

describe('DeckInspectView', () => {
  beforeEach(() => {
    useCardInfoStore.setState({ info: new Map(), missing: new Set() });
    Object.defineProperty(window, 'matchMedia', {
      writable: true,
      value: vi.fn().mockImplementation((query: string) => ({
        matches: false,
        media: query,
        addEventListener: vi.fn(),
        removeEventListener: vi.fn(),
        addListener: vi.fn(),
        removeListener: vi.fn(),
      })),
    });
    vi.spyOn(api, 'lookupCards').mockImplementation(async (entries) => entries.map((e) => CATALOG.get((e.cardName ?? '').toLowerCase()) ?? null) as unknown as CardView[]);
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('detects commander decks and formats copied text with a Commander section', () => {
    expect(isCommanderDeck(99, 1)).toBe(true);
    expect(isCommanderDeck(98, 2)).toBe(true);
    expect(isCommanderDeck(59, 1)).toBe(true);
    expect(isCommanderDeck(60, 15)).toBe(false);

    const text = formatInspectDeckText(
      [{ cardName: 'Forest', setCode: '', cardNumber: '', amount: 99 }],
      [{ cardName: 'Jetmir, Nexus of Revels', setCode: 'SNC', cardNumber: '193', amount: 1 }],
      true,
    );
    expect(text).toBe('Commander\n1 Jetmir, Nexus of Revels (SNC) 193\n\nDeck\n99 Forest\n');
  });

  it('renders a Commander spotlight and defaults the inspector preview to the commander', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', { writable: true, value: { writeText } });

    const main: DeckCardInfo[] = [
      { cardName: 'Forest', setCode: '', cardNumber: '', amount: 99 },
    ];
    const sideboard: DeckCardInfo[] = [
      { cardName: 'Jetmir, Nexus of Revels', setCode: '', cardNumber: '', amount: 1 },
    ];

    render(
      <DeckInspectView
        deckName="Nexus Carnival"
        opponentName="Rocco Revelmaster"
        archetype="Aggro"
        colors="WRG"
        tagline="Amass nine creatures and drop Jetmir."
        main={main}
        sideboard={sideboard}
      />,
    );

    const commanderRegion = screen.getByRole('region', { name: 'Commander' });
    expect(within(commanderRegion).getAllByText('Jetmir, Nexus of Revels').length).toBeGreaterThanOrEqual(1);
    expect(screen.queryByRole('region', { name: /Sideboard/i })).toBeNull();

    await waitFor(() => {
      const inspector = screen.getByRole('complementary', { name: 'Jetmir, Nexus of Revels' });
      expect(within(inspector).getByText('1× Commander')).toBeTruthy();
      expect(within(inspector).getByText('5/4', { selector: 'p' })).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('button', { name: 'Copy list' }));
    await waitFor(() => {
      expect(writeText).toHaveBeenCalledWith('Commander\n1 Jetmir, Nexus of Revels\n\nDeck\n99 Forest\n');
    });
  });

  it('groups constructed cards by type, shows mana curve, toggles visual/list, filters, and flips DFCs', async () => {
    const main: DeckCardInfo[] = [
      { cardName: 'Fable of the Mirror-Breaker', setCode: '', cardNumber: '', amount: 4 },
      { cardName: 'Lightning Bolt', setCode: '', cardNumber: '', amount: 4 },
      { cardName: 'Forest', setCode: '', cardNumber: '', amount: 52 },
    ];
    const sideboard: DeckCardInfo[] = [
      { cardName: 'Jetmir, Nexus of Revels', setCode: '', cardNumber: '', amount: 15 },
    ];

    render(
      <DeckInspectView
        deckName="Mirror Burn"
        main={main}
        sideboard={sideboard}
      />,
    );

    await waitFor(() => {
      expect(screen.getByRole('region', { name: 'Instants & Sorceries: 4' })).toBeTruthy();
      expect(screen.getByRole('region', { name: 'Enchantments: 4' })).toBeTruthy();
      expect(screen.getByRole('region', { name: 'Lands: 52' })).toBeTruthy();
      expect(screen.getByRole('img', { name: /Mana curve:/i })).toBeTruthy();
    });

    // Switch to List view
    fireEvent.click(screen.getByRole('button', { name: 'List' }));
    expect(screen.getByRole('button', { name: /4\s*Lightning Bolt/i })).toBeTruthy();

    // Select Fable and flip its face
    fireEvent.click(screen.getByRole('button', { name: /4\s*Fable of the Mirror-Breaker/i }));
    const flipButton = await screen.findByRole('button', { name: 'Flip card' });
    fireEvent.click(flipButton);
    await waitFor(() => {
      const inspector = screen.getByRole('complementary', { name: 'Fable of the Mirror-Breaker' });
      expect(within(inspector).getByRole('heading', { name: 'Reflection of Kiki-Jiki' })).toBeTruthy();
    });

    // Filter cards and clear
    const input = screen.getByPlaceholderText('Filter cards…');
    fireEvent.change(input, { target: { value: 'zzzz-none' } });
    expect(screen.getByText('No cards match "zzzz-none".')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: 'Clear filter' }));
    expect(screen.getByRole('button', { name: /4\s*Lightning Bolt/i })).toBeTruthy();
  });
});
