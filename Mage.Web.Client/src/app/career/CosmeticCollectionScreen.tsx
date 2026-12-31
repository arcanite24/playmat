import { Check, Crown, ExternalLink, Eye, Heart, Lock, PawPrint, Search, Stamp, X } from 'lucide-react';
import { useEffect, useMemo, useState, type CSSProperties } from 'react';
import { Link, useSearchParams } from 'react-router-dom';
import type { CareerCatalogItem } from '../../protocol/generated/views';
import { api } from '../connection';
import { formatNumber, registerMessages, useI18n, useT, type MessageKey } from '../i18n';
import messages from '../i18n/en/career';
import supportMessages from '../i18n/en/support';
import { clothOf, clothSwatch, playmatFit } from '../match/playmats';
import { useServerInfo } from '../queries';
import { useSession } from '../stores/session';
import { useSettings } from '../stores/settings';
import { notify } from '../stores/toasts';
import { useThankYou } from '../support/supportData';
import { Button } from '../ui/Button';
import { CardFace } from '../ui/CardFace';
import { resolveCardStyle, useMyCardStyles } from '../ui/cardStyles';
import { TiltCard } from '../ui/cardTreatments/TiltCard';
import { FINISH_LABELS, TREATMENT_LABELS } from '../ui/cardTreatments/types';
import { catalogName, loadCatalog, RARITY_COLORS, useCatalog, type Rarity } from '../ui/cosmeticsCatalog';
import { Dialog } from '../ui/Dialog';
import { LandStyleContext, PAINTED_STYLE } from '../ui/landStyles';
import { Art } from './Art';
import { equipStyle } from './capsules/capsuleData';
import { ItemShowcase, type ShowcaseItem } from './capsules/ItemShowcase';
import { buyCosmetic, useCareerAchievements, useCareerLevels, useCareerLook, useCareerState, type CareerLook } from './careerData';
import { CareerAvatar } from './CareerScreen';
import {
  buildCollectionEntries,
  COLLECTION_CATEGORIES,
  COLLECTION_RARITIES,
  COLLECTION_SORTS,
  COLLECTION_SOURCES,
  collectionStats,
  filterAndSortCollection,
  SORT_LABEL_KEYS,
  type CollectionCategory,
  type CollectionEntry,
  type CollectionOwnership,
  type CollectionSort,
  type CollectionSourceFilter,
} from './cosmeticCollectionModel';
import { TitleText } from './LookParts';
import { PlateFrame } from './PlateFrame';
import styles from './CosmeticCollectionScreen.module.css';

registerMessages(messages);
registerMessages(supportMessages);

const EMPTY_LOOK: CareerLook = { avatar: null, title: null };
const EMPTY_STYLES: Record<string, string> = {};
const SPECKS = [[12, 8], [52, 10], [14, 33], [50, 32]];

function parseCategory(raw: string | null): CollectionCategory {
  return raw && (COLLECTION_CATEGORIES as readonly string[]).includes(raw) ? (raw as CollectionCategory) : 'all';
}

function parseOwnership(raw: string | null): CollectionOwnership {
  return raw === 'unlocked' || raw === 'locked' ? raw : 'all';
}

function parseRarity(raw: string | null): Rarity | 'all' {
  return raw && (COLLECTION_RARITIES as readonly string[]).includes(raw) ? (raw as Rarity) : 'all';
}

function parseSource(raw: string | null): CollectionSourceFilter {
  return raw && (COLLECTION_SOURCES as readonly string[]).includes(raw) ? (raw as CollectionSourceFilter) : 'all';
}

function parseSort(raw: string | null): CollectionSort {
  return raw && (COLLECTION_SORTS as readonly string[]).includes(raw) ? (raw as CollectionSort) : 'unlocked';
}

export function CosmeticCollectionScreen() {
  const t = useT();
  const locale = useI18n((state) => state.locale);
  const user = useSession((session) => session.userName);
  const serverInfo = useServerInfo().data;
  const career = serverInfo?.career === true;
  const support = serverInfo?.support === true;

  const catalog = useCatalog();
  const levels = useCareerLevels(career);
  const achievements = useCareerAchievements(career);
  const careerState = useCareerState();
  const thanks = useThankYou();
  const wornStyles = useMyCardStyles() ?? EMPTY_STYLES;
  const look = useCareerLook((state) => state.looks[user.toLowerCase()]) ?? EMPTY_LOOK;
  const matCloth = useSettings((state) => state.settings.matCloth);

  const [params, setParams] = useSearchParams();
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [inspecting, setInspecting] = useState<{ item: ShowcaseItem; from: HTMLElement } | null>(null);
  const [busyKey, setBusyKey] = useState<string | null>(null);

  useEffect(() => {
    if (career && catalog.length === 0) {
      void loadCatalog(() => api.careerCosmetics());
    }
  }, [career, catalog.length]);

  const category = parseCategory(params.get('cat'));
  const ownership = parseOwnership(params.get('own'));
  const rarity = parseRarity(params.get('rarity'));
  const source = parseSource(params.get('src'));
  const sort = parseSort(params.get('sort'));
  const search = params.get('q') ?? '';

  const updateParam = (patch: Record<string, string | null>) => {
    const next = new URLSearchParams(params);
    for (const [key, value] of Object.entries(patch)) {
      if (!value || value === 'all' || (key === 'sort' && value === 'unlocked')) {
        next.delete(key);
      } else {
        next.set(key, value);
      }
    }
    setParams(next, { replace: true });
  };

  const resetFilters = () => {
    setParams({}, { replace: true });
  };

  const showSupporter = support || thanks.shows('frame') || thanks.shows('title') || thanks.shows('sleeve');
  const playerLevel = levels.data?.level ?? careerState.data?.profile?.level ?? null;
  const playerCoins = careerState.data?.profile?.coins ?? null;
  const hasCareerProfile = Boolean(careerState.data?.profile);

  const entries = useMemo(() => buildCollectionEntries({
    catalog,
    unlocks: levels.data?.unlocks ?? [],
    achievements: achievements.data ?? [],
    look,
    matCloth,
    wornStyles,
    thanks,
    showSupporter,
    playerLevel,
    playerCoins,
    locale,
    t,
  }), [catalog, levels.data?.unlocks, achievements.data, look, matCloth, wornStyles, thanks, showSupporter, playerLevel, playerCoins, locale, t]);

  const stats = useMemo(() => collectionStats(entries), [entries]);

  const shown = useMemo(
    () => filterAndSortCollection(entries, { category, ownership, rarity, source, search, sort }),
    [entries, category, ownership, rarity, source, search, sort],
  );

  const selected = useMemo(
    () => (selectedKey ? entries.find((entry) => entry.key === selectedKey) ?? null : null),
    [entries, selectedKey],
  );

  const hasFilters = category !== 'all' || ownership !== 'all' || rarity !== 'all' || source !== 'all' || search.trim().length > 0;
  const statusAnnouncement = t('collection.statusAnnouncement', {
    count: shown.length,
    sort: t(SORT_LABEL_KEYS[sort]),
  });

  const handleEquip = async (entry: CollectionEntry) => {
    if (!entry.owned || busyKey) return;
    if (entry.isSupporter && entry.supporterKind) {
      const kind = entry.supporterKind;
      if (kind === 'playmat') {
        useSettings.getState().update({ matCloth: entry.equipped ? 'default' : entry.id });
        return;
      }
      if (kind === 'pet') {
        thanks.choose({ pet: !entry.equipped, petId: entry.id });
        return;
      }
      if (kind === 'frame' || kind === 'title' || kind === 'flair') {
        thanks.choose({ [kind]: !entry.equipped });
        return;
      }
      return;
    }

    const item = entry.item;
    if (!item?.id) return;
    if (item.kind === 'playmat') {
      useSettings.getState().update({ matCloth: entry.equipped ? 'default' : item.id });
      return;
    }
    if (item.kind === 'cardstyle' && item.card) {
      setBusyKey(entry.key);
      try {
        await equipStyle(item.card, entry.equipped ? null : item.id);
      } catch (reason) {
        notify(t('career.failed'), reason instanceof Error ? reason.message : String(reason), 'error');
      } finally {
        setBusyKey(null);
      }
      return;
    }

    const chooseLook = useCareerLook.getState().choose;
    switch (item.kind) {
      case 'avatar':
        chooseLook(user, { avatar: entry.equipped ? null : item.id });
        break;
      case 'title':
        chooseLook(user, { title: entry.equipped ? null : item.id });
        if (!entry.equipped && thanks.has('title') && thanks.wear.title) thanks.choose({ title: false });
        break;
      case 'frame':
        chooseLook(user, { frame: entry.equipped ? null : item.id });
        if (!entry.equipped && thanks.has('frame') && thanks.wear.frame) thanks.choose({ frame: false });
        break;
      case 'cmdframe':
        chooseLook(user, { commandFrame: entry.equipped ? null : item.id });
        break;
      case 'pet':
        chooseLook(user, { pet: entry.equipped ? null : item.id });
        if (!entry.equipped && thanks.pet !== null) thanks.choose({ pet: false });
        break;
      case 'arrow':
        chooseLook(user, { arrow: entry.equipped ? null : item.id });
        break;
      case 'spark':
        chooseLook(user, { spark: entry.equipped ? null : item.id });
        break;
      case 'stamp':
        chooseLook(user, { stamp: entry.equipped ? null : item.id });
        break;
      case 'land':
        chooseLook(user, { lands: entry.equipped ? null : item.id });
        break;
    }
  };

  const handleBuy = async (entry: CollectionEntry) => {
    if (entry.owned || entry.price <= 0 || busyKey) return;
    setBusyKey(entry.key);
    try {
      await buyCosmetic(entry.kind, entry.id);
      notify(t('collection.detail.bought', { name: entry.name }), '');
    } catch (reason) {
      notify(t('collection.detail.buyFailed'), reason instanceof Error ? reason.message : String(reason), 'error');
    } finally {
      setBusyKey(null);
    }
  };

  const canDirectEquip = (entry: CollectionEntry) => {
    if (!entry.owned) return false;
    return entry.kind !== 'sleeve' && entry.kind !== 'emote';
  };

  const loading = career && catalog.length === 0 && levels.isLoading;

  return (
    <div className={styles.scroll}>
      <div className={styles.page}>
      <header className={styles.header}>
        <div className={styles.headerTop}>
          <div className={styles.titleGroup}>
            <h1 className={styles.title}>{t('collection.title')}</h1>
            <p className={styles.subtitle}>{t('collection.subtitle')}</p>
          </div>
          <div className={styles.progressSummary}>
            <div className={styles.progressText}>
              <span className={styles.progressCount}>
                {t('collection.unlockedCount', {
                  unlocked: formatNumber(stats.unlocked),
                  total: formatNumber(stats.total),
                })}
              </span>
              <span className={styles.progressPercent}>{stats.percent}%</span>
            </div>
            <div
              className={styles.progressTrack}
              role="progressbar"
              aria-label={t('collection.progressLabel')}
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={stats.percent}
            >
              <span className={styles.progressFill} style={{ transform: `scaleX(${stats.percent / 100})` }} />
            </div>
          </div>
        </div>

        <div className={styles.rarityRow} role="group" aria-label={t('collection.filter.rarity')}>
          {COLLECTION_RARITIES.map((tier) => {
            const count = stats.byRarity[tier];
            const active = rarity === tier;
            return (
              <button
                key={tier}
                type="button"
                className={styles.rarityPill}
                style={{ '--rarity': RARITY_COLORS[tier] } as CSSProperties}
                aria-pressed={active}
                onClick={() => updateParam({ rarity: active ? 'all' : tier })}
              >
                <span className={styles.rarityDot} aria-hidden="true" />
                <span className={styles.rarityLabel}>{t(`career.rarity.${tier}` as MessageKey)}</span>
                <span className={styles.rarityNums}>{count.unlocked}/{count.total}</span>
              </button>
            );
          })}
        </div>
      </header>

      <div className={styles.categoryTabs} role="tablist" aria-label={t('collection.filter.categories')}>
        {COLLECTION_CATEGORIES.map((cat) => {
          const count = stats.byCategory[cat];
          if (cat !== 'all' && count.total === 0) return null;
          return (
            <button
              key={cat}
              type="button"
              role="tab"
              aria-selected={category === cat}
              className={styles.catTab}
              onClick={() => updateParam({ cat })}
            >
              {t(`collection.cat.${cat}` as MessageKey)}
              <span className={styles.catCount}>{count.unlocked}/{count.total}</span>
            </button>
          );
        })}
      </div>

      <section className={styles.toolbar} aria-label={t('collection.filter.categories')}>
        <div className={styles.searchWrap}>
          <Search size={16} aria-hidden="true" />
          <input
            type="search"
            className={styles.searchInput}
            value={search}
            onChange={(event) => updateParam({ q: event.target.value || null })}
            placeholder={t('collection.searchPlaceholder')}
            aria-label={t('collection.searchLabel')}
          />
          {search && (
            <button
              type="button"
              className={styles.clearBtn}
              onClick={() => updateParam({ q: null })}
              aria-label={t('collection.clearSearch')}
            >
              <X size={14} aria-hidden="true" />
            </button>
          )}
        </div>

        <div className={styles.segmented} role="group" aria-label={t('collection.filter.ownership')}>
          {(['all', 'unlocked', 'locked'] as const).map((mode) => (
            <button
              key={mode}
              type="button"
              className={styles.segBtn}
              aria-pressed={ownership === mode}
              onClick={() => updateParam({ own: mode })}
            >
              {t(`collection.ownership.${mode}` as MessageKey)}
            </button>
          ))}
        </div>

        <label className={styles.selectLabel}>
          {t('collection.filter.source')}
          <select
            className={styles.select}
            value={source}
            onChange={(event) => updateParam({ src: event.target.value })}
          >
            {COLLECTION_SOURCES.map((src) => (
              <option key={src} value={src}>{t(`collection.src.${src}` as MessageKey)}</option>
            ))}
          </select>
        </label>

        <label className={styles.selectLabel}>
          {t('collection.filter.sort')}
          <select
            className={styles.select}
            value={sort}
            onChange={(event) => updateParam({ sort: event.target.value })}
          >
            {COLLECTION_SORTS.map((mode) => (
              <option key={mode} value={mode}>{t(SORT_LABEL_KEYS[mode])}</option>
            ))}
          </select>
        </label>

        <div className={styles.toolbarMeta}>
          <span>{t('collection.resultsCount', { count: shown.length })}</span>
          {hasFilters && (
            <button type="button" className={styles.resetBtn} onClick={resetFilters}>
              {t('collection.resetFilters')}
            </button>
          )}
        </div>
      </section>

      <p role="status" className={styles.srOnly}>{statusAnnouncement}</p>

      {loading ? (
        <div className={styles.notice}>
          <p>{t('collection.loading')}</p>
        </div>
      ) : entries.length === 0 ? (
        <div className={styles.notice}>
          <h2>{t('collection.title')}</h2>
          <p>{t('collection.noCareer')}</p>
        </div>
      ) : shown.length === 0 ? (
        <div className={styles.notice}>
          <h2>{t('collection.empty')}</h2>
          <p>{t('collection.emptyHint')}</p>
          {hasFilters && (
            <Button variant="print" size="sm" onClick={resetFilters}>{t('collection.resetFilters')}</Button>
          )}
        </div>
      ) : (
        <ul className={styles.grid}>
          {shown.map((entry) => (
            <li key={entry.key} className={styles.gridItem}>
              <button
                type="button"
                className={[
                  styles.card,
                  !entry.owned ? styles.cardLocked : '',
                  entry.equipped ? styles.cardEquipped : '',
                ].join(' ')}
                style={{ '--rarity': RARITY_COLORS[entry.rarity] } as CSSProperties}
                onClick={() => setSelectedKey(entry.key)}
                aria-label={`${entry.name}, ${t(`career.rarity.${entry.rarity}` as MessageKey)}, ${entry.equipped ? t('collection.badge.equipped') : entry.owned ? t('collection.badge.unlocked') : t('collection.badge.locked')}, ${entry.howSummary}`}
              >
                <div className={styles.cardHead}>
                  <span className={styles.rarityTag}>
                    <span className={styles.rarityDot} aria-hidden="true" />
                    {t(`career.rarity.${entry.rarity}` as MessageKey)}
                  </span>
                  <span
                    className={[
                      styles.statusBadge,
                      entry.equipped ? styles.statusEquipped : entry.owned ? styles.statusUnlocked : styles.statusLocked,
                    ].join(' ')}
                  >
                    {entry.equipped ? <Check size={11} aria-hidden="true" /> : entry.owned ? <Check size={11} aria-hidden="true" /> : <Lock size={11} aria-hidden="true" />}
                    {entry.equipped ? t('collection.badge.equipped') : entry.owned ? t('collection.badge.unlocked') : t('collection.badge.locked')}
                  </span>
                </div>

                <div className={styles.preview}>
                  <CosmeticPreview entry={entry} user={user} locale={locale} avatarId={look.avatar} />
                </div>

                <div className={styles.cardBody}>
                  <span className={styles.cardName}>{entry.name}</span>
                  <span className={styles.cardKind}>{t(`collection.cat.${entry.category}` as MessageKey)}</span>
                  <span className={styles.cardSource}>
                    {!entry.owned && <Lock size={11} aria-hidden="true" />}
                    {entry.howSummary}
                  </span>
                </div>
              </button>
            </li>
          ))}
        </ul>
      )}

      <Dialog
        open={Boolean(selected)}
        onOpenChange={(open) => !open && setSelectedKey(null)}
        title={selected?.name ?? ''}
        width="md"
      >
        {selected && (
          <div className={styles.detail}>
            <div className={styles.detailTop}>
              <div className={styles.detailPreview}>
                <CosmeticPreview entry={selected} user={user} locale={locale} avatarId={look.avatar} large />
              </div>
              <div className={styles.detailMeta}>
                <div className={styles.detailBadges}>
                  <span
                    className={styles.rarityPill}
                    style={{ '--rarity': RARITY_COLORS[selected.rarity], cursor: 'default' } as CSSProperties}
                  >
                    <span className={styles.rarityDot} aria-hidden="true" />
                    <span className={styles.rarityLabel}>{t(`career.rarity.${selected.rarity}` as MessageKey)}</span>
                  </span>
                  <span
                    className={[
                      styles.statusBadge,
                      selected.equipped ? styles.statusEquipped : selected.owned ? styles.statusUnlocked : styles.statusLocked,
                    ].join(' ')}
                  >
                    {selected.equipped ? t('collection.badge.equipped') : selected.owned ? t('collection.badge.unlocked') : t('collection.badge.locked')}
                  </span>
                  {selected.isSupporter && (
                    <span className={[styles.statusBadge, styles.statusEquipped].join(' ')}>
                      <Heart size={11} aria-hidden="true" fill="currentColor" />
                      {t('collection.badge.supporter')}
                    </span>
                  )}
                </div>
                <p className={styles.detailInfo}>{t(`collection.cat.${selected.category}` as MessageKey)}</p>
                {selected.card && <p className={styles.detailInfo}>{t('collection.detail.cardLabel', { card: selected.card })}</p>}
                {selected.series && <p className={styles.detailInfo}>{t('collection.detail.seriesLabel', { series: selected.series })}</p>}
                {selected.owned && selected.kind === 'sleeve' && (
                  <p className={styles.detailHint}>{t('collection.detail.sleeveHint')}</p>
                )}
                {selected.owned && selected.kind === 'emote' && (
                  <p className={styles.detailHint}>{t('collection.detail.emoteHint')}</p>
                )}
              </div>
            </div>

            <section className={styles.unlockSection} aria-labelledby="collection-unlock-heading">
              <h3 id="collection-unlock-heading" className={styles.unlockTitle}>
                {selected.owned ? t('collection.detail.howEarned') : t('collection.detail.howToUnlock')}
              </h3>
              <ul className={styles.unlockList}>
                {selected.unlockSteps.map((step, index) => (
                  <li key={`${step.kind}-${index}`} className={styles.unlockItem}>
                    <div className={styles.unlockText}>
                      <b>{step.label}</b>
                      {step.detail && <small>{step.detail}</small>}
                      {step.progress && <small>{step.progress}</small>}
                    </div>
                    {step.route && step.routeLabelKey && (
                      <Link className={styles.linkBtn} to={step.route} onClick={() => setSelectedKey(null)}>
                        {t(step.routeLabelKey)}
                        <ExternalLink size={12} aria-hidden="true" />
                      </Link>
                    )}
                  </li>
                ))}
              </ul>
            </section>

            <div className={styles.detailActions}>
              {canDirectEquip(selected) && (
                <Button
                  variant={selected.equipped ? 'quiet' : 'decision'}
                  busy={busyKey === selected.key}
                  onClick={() => void handleEquip(selected)}
                >
                  {selected.equipped ? t('collection.detail.unequip') : t('collection.detail.equip')}
                </Button>
              )}
              {!selected.owned && selected.price > 0 && hasCareerProfile && (
                <Button
                  variant="decision"
                  busy={busyKey === selected.key}
                  disabled={playerCoins !== null && playerCoins < selected.price}
                  onClick={() => void handleBuy(selected)}
                >
                  {t('collection.detail.buy', { coins: formatNumber(selected.price) })}
                </Button>
              )}
              {selected.owned && selected.kind === 'cardstyle' && selected.card && selected.id && (
                <Button
                  variant="print"
                  icon={<Eye size={14} aria-hidden="true" />}
                  onClick={(event) => {
                    const resolved = resolveCardStyle(selected.id, selected.card!);
                    if (!resolved) return;
                    setInspecting({
                      item: {
                        kind: 'cardstyle',
                        id: selected.id,
                        card: selected.card!,
                        art: resolved.art,
                        name: selected.card!,
                        rarity: selected.rarity,
                        treatment: resolved.treatment,
                        finish: resolved.finish,
                        layers: resolved.layers,
                        source: selected.series ?? undefined,
                        note: `${TREATMENT_LABELS[resolved.treatment]} · ${FINISH_LABELS[resolved.finish]}`,
                      },
                      from: event.currentTarget,
                    });
                  }}
                >
                  {t('collection.detail.inspect3d')}
                </Button>
              )}
            </div>
          </div>
        )}
      </Dialog>

      {inspecting && (
        <ItemShowcase
          key={inspecting.item.id}
          item={inspecting.item}
          origin={inspecting.from}
          onClose={() => setInspecting(null)}
        />
      )}
      </div>
    </div>
  );
}

function CosmeticPreview({ entry, user, locale, avatarId, large = false }: {
  entry: CollectionEntry;
  user: string;
  locale: string;
  avatarId: string | null;
  large?: boolean;
}) {
  const item = entry.item;
  switch (entry.kind) {
    case 'avatar':
      return <CareerAvatar id={entry.id} name={user} size={large ? 96 : 68} />;
    case 'title':
      return (
        <span className={styles.titlePreview}>
          {entry.isSupporter
            ? <span style={{ color: 'var(--brass-ink)', fontFamily: 'var(--font-print)', fontWeight: 700 }}>{entry.name}</span>
            : <TitleText as="span" id={entry.id} />}
        </span>
      );
    case 'frame':
      return (
        <span style={entry.isSupporter ? { borderRadius: '50%', outline: '2px solid var(--brass)', outlineOffset: 3, display: 'inline-grid' } : undefined}>
          <PlateFrame frame={entry.isSupporter ? null : entry.id}>
            <CareerAvatar id={avatarId} name={user} size={large ? 76 : 56} />
          </PlateFrame>
        </span>
      );
    case 'flair':
      return (
        <span className={styles.flairPreview} aria-hidden="true">
          <Heart size={large ? 36 : 26} fill="currentColor" />
        </span>
      );
    case 'cmdframe':
      return (
        <span
          className={styles.cmdFramePreview}
          style={{
            '--cmd-ring': item?.ring ?? '#e2c27a',
            '--cmd-accent': item?.accent ?? '#9e7328',
            width: large ? 84 : 60,
            height: large ? 114 : 82,
          } as CSSProperties}
          aria-hidden="true"
        >
          <Crown size={large ? 30 : 22} />
        </span>
      );
    case 'sleeve':
      return (
        <span className={styles.sleevePreview} style={large ? { width: 100 } : undefined}>
          <CardFace card={{ name: '' }} hidden sleeve={entry.isSupporter ? 'supporter' : item?.color} size="normal" />
        </span>
      );
    case 'playmat': {
      const cloth = clothOf(entry.id);
      const fit = playmatFit(entry.id);
      return (
        <span
          className={[styles.playmatPreview, large ? styles.playmatLarge : ''].join(' ')}
          style={cloth ? clothSwatch(cloth) : { background: item?.dye ?? '#2c4a3e' }}
        >
          <Art
            kind="playmat"
            id={entry.id}
            size={large ? 220 : 116}
            className={fit === 'emblem' ? styles.playmatPrint : styles.playmatScene}
          />
        </span>
      );
    }
    case 'pet':
      return (
        <Art
          kind="companion"
          id={entry.id}
          size={large ? 104 : 74}
          fallback={<PawPrint size={large ? 48 : 34} aria-hidden="true" />}
        />
      );
    case 'emote':
      return <EmotePreview item={item} locale={locale} large={large} />;
    case 'arrow':
      return (
        <svg className={styles.sampleSvg} style={large ? { width: 120, height: 70 } : undefined} viewBox="0 0 64 40" aria-hidden="true">
          <path d="M6 34C18 10 38 6 54 10" fill="none" stroke={item?.color ?? 'var(--ink-soft)'} strokeWidth="4" strokeLinecap="round" />
          <path d="M46 3l12 7-11 9" fill="none" stroke={item?.color ?? 'var(--ink-soft)'} strokeWidth="4" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      );
    case 'spark':
      return (
        <svg className={styles.sampleSvg} style={large ? { width: 120, height: 70 } : undefined} viewBox="0 0 64 40" aria-hidden="true">
          {Array.from({ length: 8 }, (_, index) => {
            const angle = (index / 8) * Math.PI * 2;
            const paint = item?.color ?? 'var(--ink-soft)';
            return <line key={index} x1={32 + 6 * Math.cos(angle)} y1={20 + 6 * Math.sin(angle)} x2={32 + 16 * Math.cos(angle)} y2={20 + 16 * Math.sin(angle)} stroke={paint} strokeWidth="2.5" strokeLinecap="round" />;
          })}
          {SPECKS.map(([x, y]) => <circle key={`${x}-${y}`} cx={x} cy={y} r="2" fill={item?.color ?? 'var(--ink-soft)'} />)}
        </svg>
      );
    case 'stamp':
      return <Art kind="stamp" id={entry.id} size={large ? 92 : 62} fallback={<Stamp size={large ? 48 : 34} aria-hidden="true" />} />;
    case 'land':
      return item?.set ? <SetMark set={item.set} large={large} /> : <PaintedLand styleId={entry.id} large={large} />;
    case 'cardstyle': {
      const card = item?.card ?? item?.name ?? '';
      const resolved = resolveCardStyle(entry.id, card);
      const isSpecial = Boolean(resolved && (resolved.framed || resolved.finish !== 'matte'));
      return (
        <TiltCard className={styles.cardStylePreview} style={large ? { width: 112 } : undefined} disabled={!entry.owned || !isSpecial} maxDeg={10}>
          <CardFace card={{ name: card }} size="small" treatmentOverride={resolved} />
        </TiltCard>
      );
    }
    default:
      return <span className={styles.setCode}>{catalogName(item, locale)}</span>;
  }
}

function EmotePreview({ item, locale, large }: { item?: CareerCatalogItem; locale: string; large: boolean }) {
  const stickers = item?.stickers ?? [];
  const visible = large ? stickers : stickers.slice(0, 3);
  return (
    <span className={styles.emotePreview}>
      {!item?.free && (
        <span className={styles.stickersRow}>
          {visible.map((sticker) => (
            <Art key={sticker.id} kind="sticker" id={sticker.id ?? ''} size={large ? 44 : 32} />
          ))}
        </span>
      )}
      <span>
        {visible.map((s) => (locale.startsWith('es') && s.es ? s.es : s.phrase)).filter(Boolean).join(' · ')}
      </span>
    </span>
  );
}

function SetMark({ set, large }: { set: string; large: boolean }) {
  const [failed, setFailed] = useState(false);
  if (failed) return <b className={styles.setCode}>{set}</b>;
  return (
    <img
      className={styles.setSymbol}
      style={large ? { width: 72, height: 72 } : undefined}
      src={`https://svgs.scryfall.io/sets/${set.toLowerCase()}.svg`}
      alt=""
      decoding="async"
      loading="lazy"
      onError={() => setFailed(true)}
    />
  );
}

function PaintedLand({ styleId, large }: { styleId: string; large: boolean }) {
  const styleOf = useMemo(() => () => `${PAINTED_STYLE}${styleId}`, [styleId]);
  return (
    <span className={styles.sleevePreview} style={large ? { width: 100 } : undefined}>
      <LandStyleContext.Provider value={styleOf}>
        <CardFace card={{ name: 'Forest', ownerId: 'you' }} size="normal" />
      </LandStyleContext.Provider>
    </span>
  );
}
