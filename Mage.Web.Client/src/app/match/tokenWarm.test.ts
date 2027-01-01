import { describe, expect, it } from 'vitest';
import type { ImageResolver } from '../../core/images/ImageResolver';
import { predictTokenNames, resolvePredictedTokens } from './tokenWarm';

function fakeResolver(loaded: boolean, tokens: Record<string, string> = {}) {
  const keys = Object.keys(tokens);
  return {
    linksLoaded: () => loaded,
    tokenPicturesInSet: (name: string, set: string) => {
      if (!loaded) return null;
      const upper = set.trim().toUpperCase();
      if (!upper || !name) return [];
      const exact = `${upper}/${name}`;
      const prefix = `${exact}/`;
      return keys.filter((k) => k === exact || k.startsWith(prefix)).sort();
    },
    tokenPictures: (name?: string) => {
      if (!loaded) return null;
      const nonXmage = keys.filter((k) => !k.startsWith('XMAGE/'));
      if (name === undefined) return [...new Set(nonXmage.map((k) => k.split('/')[1]))].sort();
      return nonXmage.filter((k) => k.split('/')[1] === name).sort();
    },
  } as unknown as ImageResolver;
}

describe('predictTokenNames', () => {
  it('detects creature tokens, named tokens, copy tokens, keywords, and emblems', () => {
    expect(predictTokenNames({ name: 'Krenko, Mob Boss', rules: ['{T}: Create X 1/1 red Goblin creature tokens, where X is the number of Goblins you control.'] }))
      .toEqual(['Goblin']);
    expect(predictTokenNames({ name: 'Raise the Alarm', rules: ['Create two 1/1 white Soldier creature tokens.'] }))
      .toEqual(['Soldier']);
    expect(predictTokenNames({ name: 'Adeline', rules: ['Create a 1/1 white Human Soldier creature token that is tapped and attacking.'] }))
      .toEqual(['Human Soldier']);
    expect(predictTokenNames({ name: 'Llanowar', rules: ['Create a 1/1 green and white Elf Warrior creature token.'] }))
      .toEqual(['Elf Warrior']);
    expect(predictTokenNames({ name: 'Scute Swarm', rules: ['Create a 1/1 green Insect creature token. Otherwise, create a token that\'s a copy of Scute Swarm.'] }))
      .toEqual(['Insect', 'XMAGE/Copy/1']);
    expect(predictTokenNames({ name: 'Thopter Foundry', rules: ['Create a 1/1 colorless Thopter artifact creature token with flying.'] }))
      .toEqual(['Thopter']);
    expect(predictTokenNames({ name: 'Batterskull', rules: ['Living weapon <i>(When this Equipment enters, create a 0/0 black Phyrexian Germ creature token.)</i>'] }))
      .toEqual(['Phyrexian Germ', 'Germ']);
    expect(predictTokenNames({ name: 'Dockside', rules: ['Create X Treasure tokens, where X is the number of artifacts and enchantments your opponents control.'] }))
      .toEqual(['Treasure']);
    expect(predictTokenNames({ name: 'Gilded Goose', rules: ['Create a Food token.'] }))
      .toEqual(['Food']);
    expect(predictTokenNames({ name: 'Wicked', rules: ['Create a Wicked Role token attached to target creature.'] }))
      .toEqual(['Wicked Role']);
    expect(predictTokenNames({ name: 'Thraben Inspector', rules: ['When this enters, investigate.'] }))
      .toEqual(['Clue']);
    expect(predictTokenNames({ name: 'Orcish Bowmasters', rules: ['Amass Orcs 1.'] }))
      .toEqual(['Orc Army']);
    expect(predictTokenNames({ name: 'Dreadhorde', rules: ['Amass 2.'] }))
      .toEqual(['Zombie Army']);
    expect(predictTokenNames({ name: 'Sunfall', rules: ['Incubate X.'] }))
      .toEqual(['Incubator', 'Phyrexian']);
    expect(predictTokenNames({ name: 'Rebel Gear', rules: ['For Mirrodin!'] }))
      .toEqual(['Rebel']);
    expect(predictTokenNames({ name: 'Angel of Invention', rules: ['Fabricate 2'] }))
      .toEqual(['Servo']);
    expect(predictTokenNames({ name: 'Teysa', rules: ['Afterlife 2'] }))
      .toEqual(['Spirit']);
    expect(predictTokenNames({ name: 'Court of Grace', rules: ['You become the monarch.'] }))
      .toEqual(['XMAGE/The Monarch/1']);
    expect(predictTokenNames({ name: 'Tovolar', rules: ['Daybound'] }))
      .toEqual(['XMAGE/Day/1', 'XMAGE/Night/1']);
    expect(predictTokenNames({ name: 'Saw It Coming', rules: ['Foretell {1}{U}'] }))
      .toEqual(['XMAGE/Foretell/1']);
    expect(predictTokenNames({ name: 'Liliana, Dreadhorde General', rules: ['−9: Each opponent chooses a permanent they control of each card type and sacrifices the rest.', 'You get an emblem with "Whenever a creature dies..."'] }))
      .toEqual(['Emblem Liliana']);
  });
});

describe('resolvePredictedTokens', () => {
  it('returns null before scryfall-links.json has loaded', () => {
    const resolver = fakeResolver(false);
    expect(resolvePredictedTokens({ name: 'Gilded Goose', expansionSetCode: 'ELD', rules: ['Create a Food token.'] }, undefined, resolver)).toBeNull();
  });

  it('prefers custom token choices over set printings', () => {
    const resolver = fakeResolver(true, {
      'ELD/Food/1': 'a',
      'ELD/Food/2': 'b',
      'WOE/Food': 'c',
    });
    const refs = resolvePredictedTokens(
      { name: 'Gilded Goose', expansionSetCode: 'ELD', rules: ['Create a Food token.'] },
      { Food: 'WOE/Food' },
      resolver,
    );
    expect(refs).toEqual([
      { name: 'Food', expansionSetCode: 'WOE', setCode: 'WOE', imageNumber: 0, isToken: true, mageObjectType: 'TOKEN', cardNumber: '' },
    ]);
  });

  it('resolves all multi-variant token printings in the card set and falls back bounded when absent', () => {
    const resolver = fakeResolver(true, {
      'ELD/Food/1': 'a',
      'ELD/Food/2': 'b',
      'ELD/Food/3': 'c',
      'ELD/Food/4': 'd',
      'M10/Goblin': 'g1',
      'M13/Goblin': 'g2',
      'AFR/Goblin': 'g3',
      'C14/Soldier': 's1',
    });
    expect(resolvePredictedTokens(
      { name: 'Gilded Goose', expansionSetCode: 'ELD', rules: ['Create a Food token.'] },
      undefined,
      resolver,
    )?.map((r) => `${r.setCode}/${r.name}/${r.imageNumber}`)).toEqual([
      'ELD/Food/1', 'ELD/Food/2', 'ELD/Food/3', 'ELD/Food/4',
    ]);

    expect(resolvePredictedTokens(
      { name: 'Krenko', expansionSetCode: 'JMP', rules: ['Create X 1/1 red Goblin creature tokens.'] },
      undefined,
      resolver,
    )?.map((r) => `${r.setCode}/${r.name}/${r.imageNumber}`)).toEqual([
      'AFR/Goblin/0', 'M10/Goblin/0',
    ]);

    expect(resolvePredictedTokens(
      { name: 'Trooper', expansionSetCode: 'C14', rules: ['Create a 1/1 white Human Soldier creature token.'] },
      undefined,
      resolver,
    )?.map((r) => `${r.setCode}/${r.name}/${r.imageNumber}`)).toEqual([
      'C14/Soldier/0',
    ]);
  });
});
