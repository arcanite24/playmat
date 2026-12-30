import { describe, expect, test } from 'vitest';
import type { CareerAchievement, CareerCatalogItem } from '../../protocol/generated/views';
import careerEn from '../i18n/en/career';
import coreEn from '../i18n/en/core';
import supportEn from '../i18n/en/support';
import { createTranslator } from '../i18n/translate';
import type { ThankYou } from '../support/supportData';
import {
  buildCollectionEntries,
  collectionStats,
  DEFAULT_COLLECTION_FILTERS,
  filterAndSortCollection,
} from './cosmeticCollectionModel';

const allEn = { ...coreEn, ...careerEn, ...supportEn };
const t = createTranslator({ locale: 'en', messages: allEn, fallback: allEn });

function makeThanks(owned: Partial<Record<'sleeve' | 'playmat' | 'frame' | 'title' | 'flair' | 'pet', boolean>> = {}, pet: string | null = null): ThankYou {
  return {
    has: (kind) => Boolean(owned[kind]),
    hasItem: (kind, item) => kind === 'pet' && item === 'party-corgi' && Boolean(owned.pet),
    shows: () => true,
    wear: { frame: true, flair: true, title: true, pet: true },
    pet,
    choose: () => undefined,
  };
}

const CATALOG: CareerCatalogItem[] = [
  {
    kind: 'avatar',
    id: 'owl',
    name: 'Owl',
    rarity: 'common',
    sources: [{ kind: 'level', at: 5 }],
  },
  {
    kind: 'avatar',
    id: 'fox',
    name: 'Fox',
    rarity: 'rare',
    sources: [{ kind: 'achievement', ref: 'spellslinger', at: 2 }],
  },
  {
    kind: 'avatar',
    id: 'secret-owl',
    name: 'Silent Watcher',
    rarity: 'mythic',
    sources: [{ kind: 'achievement', ref: 'hidden-gem', at: 0 }],
  },
  {
    kind: 'playmat',
    id: 'moss',
    name: 'Moss Mat',
    rarity: 'uncommon',
    price: 500,
    sources: [{ kind: 'shop', at: 500 }],
  },
  {
    kind: 'arrow',
    id: 'crimson',
    name: 'Crimson Arrow',
    rarity: 'rare',
    price: 250,
    sources: [{ kind: 'shop', at: 250 }],
  },
  {
    kind: 'sleeve',
    id: 'set-storm',
    name: 'Storm Archive',
    rarity: 'mythic',
    series: 'storm',
    sources: [{ kind: 'capsuleSet', ref: 'storm-press' }],
  },
  {
    kind: 'cardstyle',
    id: 'sol-ring-foil',
    name: 'Sol Ring',
    card: 'Sol Ring',
    rarity: 'mythic',
    series: 'atelier',
    sources: [{ kind: 'capsule', ref: 'atelier-press' }],
  },
  {
    kind: 'emote',
    id: 'basic',
    name: 'Table talk',
    rarity: 'common',
    free: true,
    sources: [{ kind: 'free', at: 0 }],
  },
];

const ACHIEVEMENTS: CareerAchievement[] = [
  {
    id: 'spellslinger',
    name: 'Spellslinger',
    text: 'Cast instants and sorceries',
    progress: 18,
    target: 25,
    tiers: [
      { text: 'Cast 10 spells', target: 10 },
      { text: 'Cast 25 spells', target: 25 },
    ],
  },
  {
    id: 'hidden-gem',
    name: 'Hidden Gem',
    text: 'Win with 1 life remaining',
    secret: true,
    achieved: false,
    progress: 0,
    target: 1,
  },
];

describe('cosmeticCollectionModel', () => {
  test('builds entries with ownership, equipped state, secret redaction, and supporter perks', () => {
    const entries = buildCollectionEntries({
      catalog: CATALOG,
      unlocks: [
        { kind: 'avatar', id: 'owl' },
        { kind: 'playmat', id: 'moss' },
        { kind: 'cardstyle', id: 'sol-ring-foil' },
      ],
      achievements: ACHIEVEMENTS,
      look: { avatar: 'owl', title: null, frame: null },
      matCloth: 'moss',
      wornStyles: { 'Sol Ring': 'sol-ring-foil' },
      thanks: makeThanks({ frame: true, title: true }),
      showSupporter: true,
      playerLevel: 3,
      playerCoins: 300,
      locale: 'en',
      t,
    });

    // 8 catalog items + 6 thank-you perks
    expect(entries).toHaveLength(14);

    const owl = entries.find((e) => e.key === 'avatar:owl')!;
    expect(owl.owned).toBe(true);
    expect(owl.equipped).toBe(true);
    expect(owl.unlockSteps[0].route).toBe('/career/progress?tab=levels');

    const fox = entries.find((e) => e.key === 'avatar:fox')!;
    expect(fox.owned).toBe(false);
    expect(fox.unlockSteps[0].detail).toBe('Cast 25 spells');
    expect(fox.unlockSteps[0].progress).toBe('18 / 25');

    const secret = entries.find((e) => e.key === 'avatar:secret-owl')!;
    expect(secret.unlockSteps[0].detail).toBeNull();
    expect(secret.unlockSteps[0].progress).toBeNull();

    const moss = entries.find((e) => e.key === 'playmat:moss')!;
    expect(moss.owned).toBe(true);
    expect(moss.equipped).toBe(true);

    const solRing = entries.find((e) => e.key === 'cardstyle:sol-ring-foil')!;
    expect(solRing.equipped).toBe(true);
    expect(solRing.unlockSteps[0].route).toBe('/career/capsules/atelier-press');

    const patronTitle = entries.find((e) => e.key === 'title:patron')!;
    expect(patronTitle.isSupporter).toBe(true);
    expect(patronTitle.owned).toBe(true);
    expect(patronTitle.equipped).toBe(true);

    const freeEmote = entries.find((e) => e.key === 'emote:basic')!;
    expect(freeEmote.owned).toBe(true);
    expect(freeEmote.isFree).toBe(true);
  });

  test('filters by category (including battlefield), ownership, rarity, source (including capsuleSet), and search', () => {
    const entries = buildCollectionEntries({
      catalog: CATALOG,
      unlocks: [{ kind: 'avatar', id: 'owl' }],
      achievements: ACHIEVEMENTS,
      look: { avatar: null, title: null },
      matCloth: 'default',
      wornStyles: {},
      thanks: makeThanks(),
      showSupporter: true,
      locale: 'en',
      t,
    });

    expect(filterAndSortCollection(entries, { ...DEFAULT_COLLECTION_FILTERS, category: 'battlefield' }).map((e) => e.id)).toEqual(['crimson']);
    expect(filterAndSortCollection(entries, { ...DEFAULT_COLLECTION_FILTERS, ownership: 'unlocked' }).map((e) => e.id).sort()).toEqual(['basic', 'owl']);
    expect(filterAndSortCollection(entries, { ...DEFAULT_COLLECTION_FILTERS, rarity: 'rare' }).map((e) => e.id).sort()).toEqual(['crimson', 'fox']);
    expect(filterAndSortCollection(entries, { ...DEFAULT_COLLECTION_FILTERS, source: 'capsule' }).map((e) => e.id).sort()).toEqual(['set-storm', 'sol-ring-foil']);
    expect(filterAndSortCollection(entries, { ...DEFAULT_COLLECTION_FILTERS, source: 'supporter' })).toHaveLength(6);
    expect(filterAndSortCollection(entries, { ...DEFAULT_COLLECTION_FILTERS, search: 'sol ring' }).map((e) => e.id)).toEqual(['sol-ring-foil']);
  });

  test('sorts across all 8 sort modes and computes completion stats', () => {
    const entries = buildCollectionEntries({
      catalog: CATALOG,
      unlocks: [{ kind: 'avatar', id: 'owl' }],
      achievements: ACHIEVEMENTS,
      look: { avatar: null, title: null },
      matCloth: 'default',
      wornStyles: {},
      thanks: makeThanks(),
      showSupporter: false,
      locale: 'en',
      t,
    });

    const stats = collectionStats(entries);
    expect(stats.total).toBe(8);
    expect(stats.unlocked).toBe(2);
    expect(stats.percent).toBe(25);
    expect(stats.byRarity.common).toEqual({ total: 2, unlocked: 2 });
    expect(stats.byCategory.battlefield).toEqual({ total: 1, unlocked: 0 });

    expect(filterAndSortCollection(entries, { ...DEFAULT_COLLECTION_FILTERS, sort: 'unlocked' })[0].owned).toBe(true);
    expect(filterAndSortCollection(entries, { ...DEFAULT_COLLECTION_FILTERS, sort: 'locked' })[0].owned).toBe(false);
    expect(filterAndSortCollection(entries, { ...DEFAULT_COLLECTION_FILTERS, sort: 'rarity-desc' })[0].rarity).toBe('mythic');
    expect(filterAndSortCollection(entries, { ...DEFAULT_COLLECTION_FILTERS, sort: 'rarity-asc' })[0].rarity).toBe('common');
    expect(filterAndSortCollection(entries, { ...DEFAULT_COLLECTION_FILTERS, sort: 'name-asc' })[0].name).toBe('Crimson Arrow');
    expect(filterAndSortCollection(entries, { ...DEFAULT_COLLECTION_FILTERS, sort: 'name-desc' })[0].name).toBe('Table talk');
    expect(filterAndSortCollection(entries, { ...DEFAULT_COLLECTION_FILTERS, sort: 'category' })[0].category).toBe('avatar');
    expect(filterAndSortCollection(entries, { ...DEFAULT_COLLECTION_FILTERS, sort: 'price-asc' }).slice(0, 2).map((e) => e.id)).toEqual(['crimson', 'moss']);
  });
});
