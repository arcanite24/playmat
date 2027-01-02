import { describe, expect, it } from 'vitest';
import type { GameView, PermanentView } from '../../protocol/generated/views';
import { autoPlayerTargetPick, identicalPick, proliferateMyTargets, proliferatePicks, singleChoice } from './autoChoice';
import type { Prompt } from './prompt';

const base = { message: '', options: {} };
const target = (targets: string[], extra: Partial<Extract<Prompt, { kind: 'target' }>> = {}): Prompt =>
  ({ ...base, kind: 'target', text: 'Select a permanent to sacrifice', targets, cards: null, required: true, chosen: [], doneLabel: null, ...extra });
const treasure = (tapped = false) => ({ name: 'Treasure', rules: ['{T}, Sacrifice this artifact: Add one mana of any color.'], tapped }) as PermanentView;

describe('singleChoice', () => {
  it('takes the only ability or required option', () => {
    expect(singleChoice({ ...base, text: '', kind: 'chooseAbility', choices: [{ id: 'crew', text: 'Crew 1' }] })).toEqual({ type: 'uuid', id: 'crew' });
    expect(singleChoice({ ...base, text: '', kind: 'chooseChoice', choice: { required: true, choices: ['Red'] } })).toEqual({ type: 'string', value: 'Red' });
    expect(singleChoice({ ...base, text: '', kind: 'chooseChoice', choice: { required: true, keyChoices: { k: 'Label' } } })).toEqual({ type: 'string', value: 'k' });
  });
  it('leaves real menus, optional ones, and mode choosers alone', () => {
    expect(singleChoice({ ...base, text: '', kind: 'chooseAbility', choices: [{ id: 'a', text: 'A' }, { id: 'b', text: 'B' }] })).toBeNull();
    expect(singleChoice({ ...base, text: '', kind: 'chooseChoice', choice: { required: false, choices: ['Red'] } })).toBeNull();
    // "Choose one or more" with 1 mode left must never auto-pick the last mode
    expect(singleChoice({ ...base, text: 'Choose mode (selected 1 of 2, min 1)', kind: 'chooseAbility', choices: [{ id: 'm2', text: 'Exile all graveyards' }] })).toBeNull();
    expect(singleChoice({ ...base, text: 'Choose mode', kind: 'chooseAbility', choices: [{ id: 'm2', text: 'Exile all graveyards' }] })).toBeNull();
    expect(singleChoice({ ...base, text: 'Choose one or more', kind: 'chooseChoice', choice: { required: true, choices: ['Last option'] } })).toBeNull();
  });
  it('never auto-picks hand abilities (like Cycling), sacrifice-self confirmations, or off-battlefield cards (#610)', () => {
    const handView = {
      players: [{ playerId: 'me', battlefield: { perm1: { name: 'Smuggler\'s Copter' } } }],
      myHand: { ent1: { id: 'ent1', name: 'Generous Ent' } },
    } as unknown as GameView;
    expect(singleChoice({
      ...base,
      message: "Choose spell or ability to play<br><font object_id='ent1'>Generous Ent</font>",
      text: 'Choose spell or ability to play Generous Ent',
      kind: 'chooseAbility',
      choices: [{ id: 'cyc', text: '1. Forestcycling {1} ({1}, Discard this card: Search your library for a Forest card.)' }],
    }, handView)).toBeNull();
    // Even without cycling keyword (e.g. MDFC/Adventure/Split in hand), never skip a 1-option hand menu
    expect(singleChoice({
      ...base,
      message: "Choose spell or ability to play<br><font object_id='ent1'>Generous Ent</font>",
      text: 'Choose spell or ability to play Generous Ent',
      kind: 'chooseAbility',
      choices: [{ id: 'adv', text: '1. Cast Adventure' }],
    }, handView)).toBeNull();
    // Battlefield permanent sacrificing itself still requires confirmation
    expect(singleChoice({
      ...base,
      message: "Choose spell or ability to play<br><font object_id='perm1'>Evolving Wilds</font>",
      text: 'Choose spell or ability to play Evolving Wilds',
      kind: 'chooseAbility',
      choices: [{ id: 'sac', text: '{T}, Sacrifice Evolving Wilds: Search your library for a basic land card.' }],
    }, handView)).toBeNull();
    // Benign single ability on a battlefield permanent still auto-picks
    expect(singleChoice({
      ...base,
      message: "Choose spell or ability to play<br><font object_id='perm1'>Smuggler's Copter</font>",
      text: "Choose spell or ability to play Smuggler's Copter",
      kind: 'chooseAbility',
      choices: [{ id: 'crew', text: 'Crew 1' }],
    }, handView)).toEqual({ type: 'uuid', id: 'crew' });
  });
});

describe('identicalPick', () => {
  const view = (battlefield: Record<string, PermanentView>) => ({ players: [{ playerId: 'me', battlefield }] }) as unknown as GameView;

  it('sacrifices one of several identical tokens', () => {
    expect(identicalPick(target(['t1', 't2', 't3']), view({ t1: treasure(), t2: treasure(), t3: treasure() }))).toBe('t1');
  });
  it('leaves a choice between different objects', () => {
    expect(identicalPick(target(['t1', 't2']), view({ t1: treasure(), t2: treasure(true) }))).toBeNull();
    expect(identicalPick(target(['t1', 'opp']), view({ t1: treasure() }))).toBeNull();
  });
  it('leaves optional choices, single remaining options, and stops once enough are chosen', () => {
    expect(identicalPick(target(['t1', 't2'], { required: false }), view({ t1: treasure(), t2: treasure() }))).toBeNull();
    expect(identicalPick(target(['t1', 't2'], { chosen: ['t1'], doneLabel: 'Done' }), view({ t1: treasure(), t2: treasure() }))).toBeNull();
    expect(identicalPick(target(['t1', 't2'], { doneLabel: 'Done' }), view({ t1: treasure(), t2: treasure() }))).toBeNull();
    // Single remaining option (e.g. "choose 1 or more" with 1 left, or server feel-bad guard) must NOT auto-pick
    expect(identicalPick(target(['t1']), view({ t1: treasure() }))).toBeNull();
    expect(identicalPick(target(['t1', 't2'], { chosen: ['t1'] }), view({ t1: treasure(), t2: treasure() }))).toBeNull();
    expect(identicalPick(target(['t1', 't2', 't3'], { chosen: ['t1'] }), view({ t1: treasure(), t2: treasure(), t3: treasure() }))).toBe('t2');
    expect(identicalPick(target(['t1', 't2', 't3'], { text: 'Choose one or more creatures', chosen: ['t1'] }), view({ t1: treasure(), t2: treasure(), t3: treasure() }))).toBeNull();
  });
  it('compares library cards by name and printing', () => {
    const forest = (set: string) => ({ name: 'Forest', expansionSetCode: set });
    const search = target(['a', 'b'], { cards: { a: forest('M21'), b: forest('M21') } });
    expect(identicalPick(search, null)).toBe('a');
    expect(identicalPick(target(['a', 'b'], { cards: { a: forest('M21'), b: forest('DOM') } }), null)).toBeNull();
  });
});

describe('proliferatePicks', () => {
  it('ticks good counters on mine and bad ones on theirs', () => {
    const prompt = target(['me', 'opp', 'walker', 'hydra', 'theirs', 'mixed'], { text: 'Select player or permanent with counters on them', required: false });
    const view = {
      players: [
        { playerId: 'me', counters: [{ name: 'poison', count: 1 }], battlefield: {
          walker: { counters: [{ name: 'loyalty', count: 3 }] },
          hydra: { counters: [{ name: '+1/+1', count: 2 }] },
          mixed: { counters: [{ name: '+1/+1', count: 1 }, { name: '-1/-1', count: 1 }] },
        } },
        { playerId: 'opp', counters: [{ name: 'poison', count: 4 }], battlefield: { theirs: { counters: [{ name: '+1/+1', count: 1 }] } } },
      ],
    } as unknown as GameView;
    expect(proliferatePicks(prompt, view, 'me')).toEqual(['opp', 'walker', 'hydra']);
  });

  it('proliferateMyTargets returns only unselected player-controlled targets', () => {
    const prompt = target(['me', 'opp', 'walker', 'hydra', 'theirs', 'mixed'], {
      text: 'Select player or permanent with counters on them',
      required: false,
      chosen: ['hydra'],
    });
    const view = {
      players: [
        { playerId: 'me', counters: [{ name: 'experience', count: 2 }], battlefield: {
          walker: { counters: [{ name: 'loyalty', count: 3 }] },
          hydra: { counters: [{ name: '+1/+1', count: 2 }] },
          mixed: { counters: [{ name: '+1/+1', count: 1 }, { name: '-1/-1', count: 1 }] },
        } },
        { playerId: 'opp', counters: [{ name: 'poison', count: 4 }], battlefield: { theirs: { counters: [{ name: '+1/+1', count: 1 }] } } },
      ],
    } as unknown as GameView;
    expect(proliferateMyTargets(prompt, view, 'me')).toEqual(['me', 'walker', 'mixed']);
  });
});

describe('autoPlayerTargetPick', () => {
  const duelView = (stackRules: string[], extra: Partial<GameView> = {}, oppLife = 20) => ({
    myPlayerId: 'me',
    players: [
      { playerId: 'me', life: 20, battlefield: {} },
      { playerId: 'opp', life: oppLife, battlefield: {} },
    ],
    stack: stackRules.length ? { s1: { id: 's1', name: 'Spell', rules: stackRules } } : {},
    ...extra,
  }) as unknown as GameView;

  it('picks opponent for harmful spells and target opponent in 1v1', () => {
    const bolt = target(['me', 'opp'], { text: 'Select any target', required: false });
    expect(autoPlayerTargetPick(bolt, duelView(['{this} deals 3 damage to any target.']), 'me')).toBe('opp');

    const thoughtseize = target(['me', 'opp'], { text: 'Select target player', required: false });
    expect(autoPlayerTargetPick(thoughtseize, duelView(['Target player reveals their hand. You choose a nonland card from it. That player discards that card.']), 'me')).toBe('opp');

    const duress = target(['opp'], { text: 'Select target opponent', required: false });
    expect(autoPlayerTargetPick(duress, duelView([]), 'me')).toBe('opp');
  });

  it('picks yourself for beneficial spells in 1v1', () => {
    const draw = target(['me', 'opp'], { text: 'Select target player', required: false });
    expect(autoPlayerTargetPick(draw, duelView(['Target player draws three cards.']), 'me')).toBe('me');

    const gain = target(['me', 'opp'], { text: 'Select target player', required: false });
    expect(autoPlayerTargetPick(gain, duelView(['Target player gains 4 life.']), 'me')).toBe('me');
  });

  it('honours server targetOutcome metadata (including modal spells)', () => {
    const modalGood = target(['me', 'opp'], { text: 'Select target player', required: false, options: { targetOutcome: 'good' } });
    expect(autoPlayerTargetPick(modalGood, duelView([]), 'me')).toBe('me');

    const modalBad = target(['me', 'opp'], { text: 'Select target player', required: false, options: { targetOutcome: 'bad' } });
    expect(autoPlayerTargetPick(modalBad, duelView([]), 'me')).toBe('opp');
  });

  it('stays manual for non-player targets, multiplayer, optional targets, starting player, hexproof mismatches, and lethal Sign in Blood', () => {
    // Creature also legal
    expect(autoPlayerTargetPick(target(['me', 'opp', 'c1'], { text: 'Select any target', required: false }), duelView(['{this} deals 3 damage to any target.']), 'me')).toBeNull();
    // Multiplayer (3 players)
    const multi = { myPlayerId: 'me', players: [{ playerId: 'me' }, { playerId: 'o1' }, { playerId: 'o2' }], stack: { s1: { rules: ['Target player discards a card.'] } } } as unknown as GameView;
    expect(autoPlayerTargetPick(target(['me', 'o1', 'o2'], { text: 'Select target player', required: false }), multi, 'me')).toBeNull();
    // Optional "up to one" target (doneLabel set)
    expect(autoPlayerTargetPick(target(['me', 'opp'], { text: 'Select up to one target player', required: false, doneLabel: 'Done' }), duelView(['Target player draws a card.']), 'me')).toBeNull();
    // Pre-game play/draw choice
    expect(autoPlayerTargetPick(target(['me', 'opp'], { text: 'Choose who goes first', marker: 'startingPlayer' }), duelView([]), 'me')).toBeNull();
    // Opponent has hexproof so only self is legal for a harmful spell: never auto-target yourself!
    expect(autoPlayerTargetPick(target(['me'], { text: 'Select target player', required: false }), duelView(['{this} deals 3 damage to any target.']), 'me')).toBeNull();
    // Sign in Blood: picks self normally, stays manual if opponent could die to the life loss
    const sib = target(['me', 'opp'], { text: 'Select target player', required: false });
    expect(autoPlayerTargetPick(sib, duelView(['Target player draws two cards and loses 2 life.']), 'me')).toBe('me');
    expect(autoPlayerTargetPick(sib, duelView(['Target player draws two cards and loses 2 life.'], {}, 2), 'me')).toBeNull();
  });

  it('keeps self-mill and library-to-graveyard target player prompts manual (GH #627)', () => {
    const pick = target(['me', 'opp'], { text: 'Select target player', required: false, options: { targetOutcome: 'bad' } });
    // Balustrade Spy
    expect(autoPlayerTargetPick(pick, duelView(['Target player reveals cards from the top of their library until they reveal a land card, then puts those cards into their graveyard.']), 'me')).toBeNull();
    // Atrocious Experiment
    expect(autoPlayerTargetPick(pick, duelView(['Target player mills two cards and draws two cards.']), 'me')).toBeNull();
    // Scavenger's Talent
    expect(autoPlayerTargetPick(pick, duelView(['Target player mills three cards.']), 'me')).toBeNull();
    // Glimpse the Unthinkable
    expect(autoPlayerTargetPick(pick, duelView(['Target player mills ten cards.']), 'me')).toBeNull();
    // Pure target opponent still auto-picks opponent
    const oppOnly = target(['opp'], { text: 'Select target opponent', required: false });
    expect(autoPlayerTargetPick(oppOnly, duelView(['Target opponent mills four cards.']), 'me')).toBe('opp');
  });
});

describe('trigger ordering and identical replacement effects', () => {
  it('never auto-picks from Pick triggered ability prompts (Ko-fi)', () => {
    const prompt = target(['a1', 'a2'], {
      text: 'Pick triggered ability (goes to the stack first)',
      options: { queryType: 'PICK_ABILITY' },
      cards: {
        a1: { id: 'a1', name: 'Ability', rules: ['Whenever you cast an enchantment spell, gain 1 life and draw a card.'] },
        a2: { id: 'a2', name: 'Ability', rules: ['At the beginning of each main phase, add mana.'] },
      },
    });
    expect(identicalPick(prompt, undefined)).toBeNull();
  });

  it('auto-picks identical replacement-effect choices ignoring [hex] ids (GH #645)', () => {
    const prompt: Prompt = {
      ...base,
      text: 'Choose replacement effect to resolve first',
      kind: 'chooseChoice',
      choice: {
        required: true,
        specialEnabled: true,
        message: 'Choose replacement effect to resolve first',
        keyChoices: {
          k1: 'Echoes of Eternity [a1b]: copy that spell',
          k2: 'Echoes of Eternity [c2d]: copy that spell',
        },
      },
    };
    expect(singleChoice(prompt)).toEqual({ type: 'string', value: 'k1' });

    const different: Prompt = {
      ...base,
      text: 'Choose replacement effect to resolve first',
      kind: 'chooseChoice',
      choice: {
        required: true,
        specialEnabled: true,
        message: 'Choose replacement effect to resolve first',
        keyChoices: {
          k1: 'Echoes of Eternity [a1b]: copy that spell',
          k2: 'Doubling Season [e3f]: create twice that many tokens',
        },
      },
    };
    expect(singleChoice(different)).toBeNull();
  });
});
