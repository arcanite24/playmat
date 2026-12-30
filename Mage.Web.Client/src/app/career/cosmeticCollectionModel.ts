import type { CareerAchievement, CareerCatalogItem, CareerCosmetic, CareerCosmeticSource } from '../../protocol/generated/views';
import type { MessageKey, Translate } from '../i18n';
import type { ThankYou, ThankYouKind } from '../support/supportData';
import { THANK_YOU } from '../support/thankYou';
import { catalogName, rarityOf, type Rarity } from '../ui/cosmeticsCatalog';
import type { CareerLook } from './careerData';
import { howToEarn, howToEarnDetail, itemKey, ownsItem, sourceWords } from './wardrobe';

export type CollectionCategory =
  | 'all'
  | 'avatar'
  | 'title'
  | 'frame'
  | 'cmdframe'
  | 'sleeve'
  | 'playmat'
  | 'pet'
  | 'emote'
  | 'battlefield'
  | 'land'
  | 'cardstyle';

export type CollectionOwnership = 'all' | 'unlocked' | 'locked';

export type CollectionSourceFilter =
  | 'all'
  | 'level'
  | 'achievement'
  | 'shop'
  | 'capsule'
  | 'ladder'
  | 'campaign'
  | 'mastery'
  | 'petBond'
  | 'supporter'
  | 'free';

export type CollectionSort =
  | 'unlocked'
  | 'locked'
  | 'rarity-desc'
  | 'rarity-asc'
  | 'name-asc'
  | 'name-desc'
  | 'category'
  | 'price-asc';

export const COLLECTION_CATEGORIES: CollectionCategory[] = [
  'all',
  'avatar',
  'title',
  'frame',
  'cmdframe',
  'sleeve',
  'playmat',
  'pet',
  'emote',
  'battlefield',
  'land',
  'cardstyle',
];

export const COLLECTION_SOURCES: CollectionSourceFilter[] = [
  'all',
  'level',
  'achievement',
  'shop',
  'capsule',
  'ladder',
  'campaign',
  'mastery',
  'petBond',
  'supporter',
  'free',
];

export const COLLECTION_RARITIES: Rarity[] = ['common', 'uncommon', 'rare', 'mythic'];

export const COLLECTION_SORTS: CollectionSort[] = [
  'unlocked',
  'locked',
  'rarity-desc',
  'rarity-asc',
  'name-asc',
  'name-desc',
  'category',
  'price-asc',
];

export const SORT_LABEL_KEYS: Record<CollectionSort, MessageKey> = {
  unlocked: 'collection.sort.unlocked',
  locked: 'collection.sort.locked',
  'rarity-desc': 'collection.sort.rarityDesc',
  'rarity-asc': 'collection.sort.rarityAsc',
  'name-asc': 'collection.sort.nameAsc',
  'name-desc': 'collection.sort.nameDesc',
  category: 'collection.sort.category',
  'price-asc': 'collection.sort.priceAsc',
};

export interface UnlockStep {
  kind: string;
  label: string;
  detail: string | null;
  progress: string | null;
  route?: string;
  routeLabelKey?: MessageKey;
  shopPrice?: number;
}

export interface CollectionEntry {
  key: string;
  kind: string;
  category: Exclude<CollectionCategory, 'all'>;
  id: string;
  name: string;
  englishName: string;
  rarity: Rarity;
  owned: boolean;
  equipped: boolean;
  isFree: boolean;
  isSupporter: boolean;
  price: number;
  series: string | null;
  card: string | null;
  item?: CareerCatalogItem;
  supporterKind?: ThankYouKind;
  sourceKinds: string[];
  howSummary: string;
  unlockSteps: UnlockStep[];
  searchText: string;
}

export interface CollectionFilters {
  category: CollectionCategory;
  ownership: CollectionOwnership;
  rarity: Rarity | 'all';
  source: CollectionSourceFilter;
  search: string;
  sort: CollectionSort;
}

export const DEFAULT_COLLECTION_FILTERS: CollectionFilters = {
  category: 'all',
  ownership: 'all',
  rarity: 'all',
  source: 'all',
  search: '',
  sort: 'unlocked',
};

export interface CollectionStats {
  total: number;
  unlocked: number;
  percent: number;
  byRarity: Record<Rarity, { total: number; unlocked: number }>;
  byCategory: Record<CollectionCategory, { total: number; unlocked: number }>;
}

const RARITY_ORDER: Record<Rarity, number> = {
  common: 0,
  uncommon: 1,
  rare: 2,
  mythic: 3,
};

const CATEGORY_ORDER: Record<Exclude<CollectionCategory, 'all'>, number> = {
  avatar: 0,
  title: 1,
  frame: 2,
  cmdframe: 3,
  sleeve: 4,
  playmat: 5,
  pet: 6,
  emote: 7,
  battlefield: 8,
  land: 9,
  cardstyle: 10,
};

export function categoryOfKind(kind: string | undefined): Exclude<CollectionCategory, 'all'> {
  if (kind === 'arrow' || kind === 'spark' || kind === 'stamp') return 'battlefield';
  if (kind === 'flair') return 'frame';
  const known: readonly string[] = COLLECTION_CATEGORIES;
  if (kind && kind !== 'all' && known.includes(kind)) {
    return kind as Exclude<CollectionCategory, 'all'>;
  }
  return 'avatar';
}

function isCatalogItemEquipped(
  item: CareerCatalogItem,
  look: CareerLook,
  matCloth: string,
  wornStyles: Record<string, string>,
  thanks: ThankYou,
): boolean {
  const id = item.id;
  if (!id) return false;
  switch (item.kind) {
    case 'avatar':
      return look.avatar === id;
    case 'title':
      return !(thanks.has('title') && thanks.wear.title) && look.title === id;
    case 'frame':
      return !(thanks.has('frame') && thanks.wear.frame) && look.frame === id;
    case 'cmdframe':
      return look.commandFrame === id;
    case 'playmat':
      return matCloth === id;
    case 'pet':
      return thanks.pet === null && look.pet === id;
    case 'arrow':
      return look.arrow === id;
    case 'spark':
      return look.spark === id;
    case 'stamp':
      return look.stamp === id;
    case 'land':
      return look.lands === id;
    case 'cardstyle':
      return Boolean(item.card && wornStyles[item.card] === id);
    default:
      return false;
  }
}

function achievementProgress(
  achievement: CareerAchievement | undefined,
  sourceAt: number,
  t: Translate,
): { detail: string | null; progress: string | null } {
  if (!achievement) return { detail: null, progress: null };
  if (achievement.secret && !achievement.achieved) return { detail: null, progress: null };
  const tierIndex = sourceAt - 1;
  const tier = tierIndex >= 0 ? achievement.tiers?.[tierIndex] : undefined;
  const detail = ((tier?.text || achievement.text) ?? '').trim() || null;
  const target = tier?.target ?? achievement.target ?? 0;
  const current = achievement.progress ?? 0;
  const progress = target > 0 ? t('collection.detail.progressRatio', { progress: Math.min(current, target), target }) : null;
  return { detail, progress };
}

function stepFromSource(
  source: CareerCosmeticSource,
  t: Translate,
  achievements: readonly CareerAchievement[],
  playerLevel: number | null | undefined,
  playerCoins: number | null | undefined,
  owned: boolean,
): UnlockStep {
  const kind = source.kind ?? 'career';
  const label = sourceWords(t, source, achievements);
  switch (kind) {
    case 'level': {
      const progress = !owned && playerLevel != null && playerLevel > 0
        ? t('collection.detail.yourLevel', { level: playerLevel })
        : null;
      return {
        kind,
        label,
        detail: null,
        progress,
        route: '/career/progress?tab=levels',
        routeLabelKey: 'collection.detail.action.levels',
      };
    }
    case 'achievement': {
      const achievement = achievements.find((entry) => entry.id === source.ref);
      const { detail, progress } = achievementProgress(achievement, source.at ?? 0, t);
      return {
        kind,
        label,
        detail,
        progress,
        route: '/career/progress?tab=achievements',
        routeLabelKey: 'collection.detail.action.achievements',
      };
    }
    case 'shop': {
      const shopPrice = source.at ?? 0;
      const progress = !owned && playerCoins != null
        ? t('collection.detail.yourCoins', { coins: playerCoins })
        : null;
      return {
        kind,
        label,
        detail: null,
        progress,
        route: '/career/shop?tab=cosmetics',
        routeLabelKey: 'collection.detail.action.shop',
        shopPrice: shopPrice > 0 ? shopPrice : undefined,
      };
    }
    case 'capsule':
    case 'capsuleSet':
      return {
        kind,
        label,
        detail: null,
        progress: null,
        route: source.ref ? `/career/capsules/${encodeURIComponent(source.ref)}` : '/career/capsules',
        routeLabelKey: 'collection.detail.action.capsule',
      };
    case 'ladder':
      return {
        kind,
        label,
        detail: null,
        progress: null,
        route: '/career/ranked',
        routeLabelKey: 'collection.detail.action.ranked',
      };
    case 'campaign':
      return {
        kind,
        label,
        detail: null,
        progress: null,
        route: source.ref?.toLowerCase().includes('academy') ? '/career/academy' : '/career/campaign',
        routeLabelKey: 'collection.detail.action.campaign',
      };
    case 'mastery':
      return {
        kind,
        label,
        detail: null,
        progress: null,
        route: '/career/progress?tab=masteries',
        routeLabelKey: 'collection.detail.action.masteries',
      };
    case 'petBond':
      return {
        kind,
        label,
        detail: null,
        progress: null,
        route: '/career/progress?tab=look',
        routeLabelKey: 'collection.detail.action.locker',
      };
    case 'free':
      return {
        kind,
        label,
        detail: null,
        progress: null,
      };
    default:
      return {
        kind,
        label,
        detail: null,
        progress: null,
        route: '/career/progress',
        routeLabelKey: 'collection.detail.action.locker',
      };
  }
}

export interface BuildCollectionInput {
  catalog: readonly CareerCatalogItem[];
  unlocks: readonly CareerCosmetic[];
  achievements: readonly CareerAchievement[];
  look: CareerLook;
  matCloth: string;
  wornStyles: Record<string, string>;
  thanks: ThankYou;
  showSupporter: boolean;
  playerLevel?: number | null;
  playerCoins?: number | null;
  locale: string;
  t: Translate;
}

export function buildCollectionEntries({
  catalog,
  unlocks,
  achievements,
  look,
  matCloth,
  wornStyles,
  thanks,
  showSupporter,
  playerLevel,
  playerCoins,
  locale,
  t,
}: BuildCollectionInput): CollectionEntry[] {
  const entries: CollectionEntry[] = [];
  const seenKeys = new Set<string>();

  for (const item of catalog) {
    if (!item.kind || !item.id) continue;
    const key = itemKey(item);
    if (seenKeys.has(key)) continue;
    seenKeys.add(key);

    const owned = ownsItem(unlocks, item);
    const equipped = owned && isCatalogItemEquipped(item, look, matCloth, wornStyles, thanks);
    const isFree = Boolean(item.free);
    const sources = item.sources ?? [];
    const price = item.price ?? 0;
    const sourceKinds = Array.from(
      new Set([
        ...sources.map((s) => s.kind).filter((k): k is string => Boolean(k)),
        ...(isFree ? ['free'] : []),
        ...(price > 0 ? ['shop'] : []),
      ]),
    );

    const steps: UnlockStep[] = sources.length > 0
      ? sources.map((source) => stepFromSource(source, t, achievements, playerLevel, playerCoins, owned))
      : price > 0
        ? [stepFromSource({ kind: 'shop', at: price }, t, achievements, playerLevel, playerCoins, owned)]
        : isFree
          ? [{ kind: 'free', label: t('collection.badge.free'), detail: null, progress: null }]
          : [{
            kind: 'career',
            label: t('career.look.inCareer'),
            detail: howToEarnDetail(item, achievements),
            progress: null,
            route: '/career/progress',
            routeLabelKey: 'collection.detail.action.locker',
          }];

    const name = catalogName(item, locale);
    const englishName = item.name ?? item.id;
    const howSummary = isFree ? t('collection.badge.free') : howToEarn(t, item, achievements);
    const category = categoryOfKind(item.kind);
    const series = item.series ?? null;
    const card = item.card ?? null;
    const searchParts = [
      name,
      englishName,
      item.id,
      item.kind,
      category,
      card ?? '',
      series ?? '',
      howSummary,
      ...steps.map((step) => `${step.label} ${step.detail ?? ''}`),
    ];

    entries.push({
      key,
      kind: item.kind,
      category,
      id: item.id,
      name,
      englishName,
      rarity: rarityOf(item),
      owned,
      equipped,
      isFree,
      isSupporter: false,
      price,
      series,
      card,
      item,
      sourceKinds,
      howSummary,
      unlockSteps: steps,
      searchText: searchParts.join(' ').toLowerCase(),
    });
  }

  if (showSupporter) {
    const supporterSpecs: {
      supporterKind: ThankYouKind;
      kind: string;
      id: string;
      name: string;
      equipped: boolean;
      detail: string | null;
      sourceText: string;
      owned: boolean;
    }[] = [
      {
        supporterKind: 'sleeve',
        kind: 'sleeve',
        id: THANK_YOU.sleeve,
        name: t('support.perk.sleeve'),
        equipped: false,
        detail: null,
        sourceText: t('collection.detail.supporterSource'),
        owned: thanks.has('sleeve'),
      },
      {
        supporterKind: 'playmat',
        kind: 'playmat',
        id: THANK_YOU.playmat,
        name: t('support.perk.playmat'),
        equipped: matCloth === THANK_YOU.playmat,
        detail: null,
        sourceText: t('collection.detail.supporterSource'),
        owned: thanks.has('playmat'),
      },
      {
        supporterKind: 'frame',
        kind: 'frame',
        id: THANK_YOU.frame,
        name: t('support.perk.frame'),
        equipped: thanks.has('frame') && thanks.wear.frame,
        detail: null,
        sourceText: t('collection.detail.supporterSource'),
        owned: thanks.has('frame'),
      },
      {
        supporterKind: 'title',
        kind: 'title',
        id: THANK_YOU.title,
        name: t('support.locker.patron'),
        equipped: thanks.has('title') && thanks.wear.title,
        detail: null,
        sourceText: t('collection.detail.supporterSource'),
        owned: thanks.has('title'),
      },
      {
        supporterKind: 'flair',
        kind: 'flair',
        id: THANK_YOU.flair,
        name: t('collection.detail.supporterFlairName'),
        equipped: thanks.has('flair') && thanks.wear.flair,
        detail: t('collection.detail.supporterFlairDesc'),
        sourceText: t('collection.detail.supporterSource'),
        owned: thanks.has('flair'),
      },
      {
        supporterKind: 'pet',
        kind: 'pet',
        id: THANK_YOU.pet,
        name: t('support.perk.pet'),
        equipped: thanks.pet === THANK_YOU.pet,
        detail: null,
        sourceText: t('collection.detail.supporterSource'),
        owned: thanks.hasItem('pet', THANK_YOU.pet),
      },
    ];

    if (thanks.hasItem('pet', 'debug-duck')) {
      supporterSpecs.push({
        supporterKind: 'pet',
        kind: 'pet',
        id: 'debug-duck',
        name: t('collection.detail.debugDuckName'),
        equipped: thanks.pet === 'debug-duck',
        detail: null,
        sourceText: t('collection.detail.debugDuckSource'),
        owned: true,
      });
    }

    for (const spec of supporterSpecs) {
      const key = `${spec.kind}:${spec.id}`;
      if (seenKeys.has(key)) continue;
      seenKeys.add(key);
      const category = categoryOfKind(spec.kind);
      entries.push({
        key,
        kind: spec.kind,
        category,
        id: spec.id,
        name: spec.name,
        englishName: spec.name,
        rarity: 'mythic',
        owned: spec.owned,
        equipped: spec.owned && spec.equipped,
        isFree: false,
        isSupporter: true,
        price: 0,
        series: null,
        card: null,
        supporterKind: spec.supporterKind,
        sourceKinds: ['supporter'],
        howSummary: spec.sourceText,
        unlockSteps: [
          {
            kind: 'supporter',
            label: spec.sourceText,
            detail: spec.detail,
            progress: null,
            route: '/support',
            routeLabelKey: 'collection.detail.action.support',
          },
        ],
        searchText: `${spec.name} ${spec.id} ${spec.kind} ${category} supporter ${spec.sourceText} ${spec.detail ?? ''}`.toLowerCase(),
      });
    }
  }

  return entries;
}

function matchesSource(entry: CollectionEntry, source: CollectionSourceFilter): boolean {
  if (source === 'all') return true;
  if (source === 'capsule') {
    return entry.sourceKinds.includes('capsule') || entry.sourceKinds.includes('capsuleSet');
  }
  return entry.sourceKinds.includes(source);
}

export function filterAndSortCollection(
  entries: readonly CollectionEntry[],
  filters: CollectionFilters,
): CollectionEntry[] {
  const needle = filters.search.trim().toLowerCase();
  const filtered = entries.filter((entry) => {
    if (filters.category !== 'all' && entry.category !== filters.category) return false;
    if (filters.ownership === 'unlocked' && !entry.owned) return false;
    if (filters.ownership === 'locked' && entry.owned) return false;
    if (filters.rarity !== 'all' && entry.rarity !== filters.rarity) return false;
    if (!matchesSource(entry, filters.source)) return false;
    if (needle && !entry.searchText.includes(needle)) return false;
    return true;
  });

  const byNameAsc = (a: CollectionEntry, b: CollectionEntry) => a.name.localeCompare(b.name);
  const byRarityDesc = (a: CollectionEntry, b: CollectionEntry) => RARITY_ORDER[b.rarity] - RARITY_ORDER[a.rarity];

  return [...filtered].sort((a, b) => {
    switch (filters.sort) {
      case 'unlocked':
        if (a.owned !== b.owned) return a.owned ? -1 : 1;
        return byRarityDesc(a, b) || byNameAsc(a, b);
      case 'locked':
        if (a.owned !== b.owned) return a.owned ? 1 : -1;
        return byRarityDesc(a, b) || byNameAsc(a, b);
      case 'rarity-desc':
        return byRarityDesc(a, b) || (a.owned === b.owned ? 0 : a.owned ? -1 : 1) || byNameAsc(a, b);
      case 'rarity-asc':
        return (RARITY_ORDER[a.rarity] - RARITY_ORDER[b.rarity]) || byNameAsc(a, b);
      case 'name-asc':
        return byNameAsc(a, b);
      case 'name-desc':
        return b.name.localeCompare(a.name);
      case 'category':
        return (CATEGORY_ORDER[a.category] - CATEGORY_ORDER[b.category]) || (a.owned === b.owned ? 0 : a.owned ? -1 : 1) || byNameAsc(a, b);
      case 'price-asc': {
        const aPriced = a.price > 0;
        const bPriced = b.price > 0;
        if (aPriced !== bPriced) return aPriced ? -1 : 1;
        return (a.price - b.price) || byNameAsc(a, b);
      }
    }
  });
}

export function collectionStats(entries: readonly CollectionEntry[]): CollectionStats {
  const byRarity: Record<Rarity, { total: number; unlocked: number }> = {
    common: { total: 0, unlocked: 0 },
    uncommon: { total: 0, unlocked: 0 },
    rare: { total: 0, unlocked: 0 },
    mythic: { total: 0, unlocked: 0 },
  };
  const byCategory = {} as Record<CollectionCategory, { total: number; unlocked: number }>;
  for (const cat of COLLECTION_CATEGORIES) {
    byCategory[cat] = { total: 0, unlocked: 0 };
  }

  let unlocked = 0;
  for (const entry of entries) {
    if (entry.owned) unlocked += 1;
    byRarity[entry.rarity].total += 1;
    if (entry.owned) byRarity[entry.rarity].unlocked += 1;
    byCategory.all.total += 1;
    if (entry.owned) byCategory.all.unlocked += 1;
    byCategory[entry.category].total += 1;
    if (entry.owned) byCategory[entry.category].unlocked += 1;
  }

  const total = entries.length;
  return {
    total,
    unlocked,
    percent: total > 0 ? Math.round((unlocked / total) * 100) : 0,
    byRarity,
    byCategory,
  };
}
