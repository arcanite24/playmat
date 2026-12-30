import { Check, ClipboardCopy, LayoutGrid, List, RotateCw, Search, X } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { DeckCardInfo } from '../../core/decks/types';
import { stripMarkup } from '../../core/game/prompt';
import type { CardView } from '../../protocol/generated/views';
import { useCardInfo } from '../decks/cardInfo';
import { deckColors, entryKey, groupDeck, groupOf, manaCurve, type DeckGroupKey, type DeckRow } from '../decks/deckModel';
import { ManaCurve } from '../decks/ManaCurve';
import { useT, type MessageKey } from '../i18n';
import { notify } from '../stores/toasts';
import { Button } from '../ui/Button';
import { CardFace } from '../ui/CardFace';
import { ManaCost } from '../ui/ManaCost';
import { PromptText } from '../ui/PromptText';
import { formatInspectDeckText, isCommanderDeck } from './deckInspectModel';
import { Pips } from './Portraits';
import styles from './DeckInspectView.module.css';

export interface DeckInspectProps {
  deckName: string;
  opponentName?: string;
  archetype?: string;
  colors?: string;
  tagline?: string;
  main: DeckCardInfo[];
  sideboard?: DeckCardInfo[];
}

type InspectZone = 'commander' | 'main' | 'sideboard';

interface SelectedCard {
  zone: InspectZone;
  key: string;
  row: DeckRow;
}

const GROUP_KEY_MAP: Record<DeckGroupKey, MessageKey> = {
  creatures: 'career.deckInspect.group.creatures',
  planeswalkers: 'career.deckInspect.group.planeswalkers',
  spells: 'career.deckInspect.group.spells',
  artifacts: 'career.deckInspect.group.artifacts',
  enchantments: 'career.deckInspect.group.enchantments',
  lands: 'career.deckInspect.group.lands',
  unknown: 'career.deckInspect.otherGroup',
};

function formatTypeLine(card: CardView): string {
  const words = (list: readonly string[] | undefined) => (list ?? []).map((word) => word.charAt(0) + word.slice(1).toLowerCase().replace(/_/g, ' '));
  const left = [...words(card.superTypes), ...words(card.cardTypes)].join(' ');
  const right = words(card.subTypes as string[] | undefined).join(' ');
  return right ? `${left} · ${right}` : left;
}

function matchesQuery(entry: DeckCardInfo, card: CardView | undefined, query: string): boolean {
  if (!query) return true;
  if (entry.cardName.toLowerCase().includes(query)) return true;
  if (!card) return false;
  if ((card.superTypes ?? []).some((type) => type.toLowerCase().includes(query))) return true;
  if ((card.cardTypes ?? []).some((type) => type.toLowerCase().includes(query))) return true;
  if ((card.subTypes ?? []).some((sub) => String(sub).toLowerCase().includes(query))) return true;
  if ((card.rules ?? []).some((line) => stripMarkup(line).toLowerCase().includes(query))) return true;
  return false;
}

/**
 * Rich, visual deck inspector shared by Ranked opponent decks and Campaign deck lists.
 * Hydrates card metadata through `useCardInfo` (batched `api.lookupCards` cached in Zustand)
 * while still painting cards immediately from names before metadata arrives.
 */
export function DeckInspectView({
  deckName,
  opponentName,
  archetype,
  colors,
  tagline,
  main,
  sideboard = [],
}: DeckInspectProps) {
  const t = useT();
  const [view, setView] = useState<'visual' | 'list'>('visual');
  const [query, setQuery] = useState('');
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [hoveredKey, setHoveredKey] = useState<string | null>(null);
  const [flippedKey, setFlippedKey] = useState<string | null>(null);
  const [mobilePreviewOpen, setMobilePreviewOpen] = useState(false);
  const [copied, setCopied] = useState(false);
  const copyTimer = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(() => () => {
    if (copyTimer.current) clearTimeout(copyTimer.current);
  }, []);

  const allEntries = useMemo(() => [...sideboard, ...main], [sideboard, main]);
  const info = useCardInfo(allEntries);
  const hasAnyInfo = useMemo(() => allEntries.some((entry) => info.has(entryKey(entry))), [allEntries, info]);

  const mainCount = useMemo(() => main.reduce((sum, entry) => sum + entry.amount, 0), [main]);
  const sideCount = useMemo(() => sideboard.reduce((sum, entry) => sum + entry.amount, 0), [sideboard]);
  const commander = isCommanderDeck(mainCount, sideCount);
  const totalCount = mainCount + sideCount;

  const curve = useMemo(() => manaCurve(main, info), [main, info]);
  const avgMana = useMemo(() => {
    let sum = 0;
    let count = 0;
    for (const entry of main) {
      const card = info.get(entryKey(entry));
      if (!card || groupOf(card) === 'lands') continue;
      sum += (card.manaValue ?? 0) * entry.amount;
      count += entry.amount;
    }
    return count > 0 ? (sum / count).toFixed(1) : null;
  }, [main, info]);

  const resolvedColors = useMemo(() => {
    if (colors && colors.trim()) return colors.trim();
    return hasAnyInfo ? deckColors(allEntries, info).join('') : '';
  }, [colors, hasAnyInfo, allEntries, info]);

  const composition = useMemo(() => {
    if (!hasAnyInfo) return null;
    let creatures = 0;
    let spells = 0;
    let lands = 0;
    for (const entry of main) {
      const group = groupOf(info.get(entryKey(entry)));
      if (group === 'creatures') creatures += entry.amount;
      else if (group === 'lands') lands += entry.amount;
      else if (group !== 'unknown') spells += entry.amount;
    }
    return { creatures, spells, lands };
  }, [hasAnyInfo, main, info]);

  const needle = query.trim().toLowerCase();
  const filteredMain = useMemo(
    () => main.filter((entry) => matchesQuery(entry, info.get(entryKey(entry)), needle)),
    [main, info, needle],
  );
  const filteredSide = useMemo(
    () => sideboard.filter((entry) => matchesQuery(entry, info.get(entryKey(entry)), needle)),
    [sideboard, info, needle],
  );

  const mainGroups = useMemo(() => {
    if (!hasAnyInfo) {
      if (filteredMain.length === 0) return [];
      const rows: DeckRow[] = filteredMain
        .map((entry) => ({ key: entryKey(entry), entry, card: info.get(entryKey(entry)) }))
        .sort((a, b) => a.entry.cardName.localeCompare(b.entry.cardName));
      return [{
        key: 'all',
        label: t('career.deckList.main'),
        count: rows.reduce((sum, row) => sum + row.entry.amount, 0),
        rows,
      }];
    }
    return groupDeck(filteredMain, info).map((group) => ({
      ...group,
      label: t(GROUP_KEY_MAP[group.key]),
    }));
  }, [hasAnyInfo, filteredMain, info, t]);

  const commanderRows = useMemo<DeckRow[]>(() => {
    if (!commander) return [];
    return filteredSide.map((entry) => ({ key: entryKey(entry), entry, card: info.get(entryKey(entry)) }));
  }, [commander, filteredSide, info]);

  const sideboardRows = useMemo<DeckRow[]>(() => {
    if (commander) return [];
    return filteredSide
      .map((entry) => ({ key: entryKey(entry), entry, card: info.get(entryKey(entry)) }))
      .sort((a, b) => (a.card?.manaValue ?? 0) - (b.card?.manaValue ?? 0) || a.entry.cardName.localeCompare(b.entry.cardName));
  }, [commander, filteredSide, info]);

  const cardIndex = useMemo(() => {
    const map = new Map<string, SelectedCard>();
    for (const entry of sideboard) {
      const key = entryKey(entry);
      const zone: InspectZone = commander ? 'commander' : 'sideboard';
      map.set(`${zone}:${key}`, { zone, key, row: { key, entry, card: info.get(key) } });
    }
    for (const entry of main) {
      const key = entryKey(entry);
      map.set(`main:${key}`, { zone: 'main', key, row: { key, entry, card: info.get(key) } });
    }
    return map;
  }, [main, sideboard, commander, info]);

  const defaultKey = useMemo(() => {
    if (commander && sideboard.length > 0) return `commander:${entryKey(sideboard[0])}`;
    if (hasAnyInfo && main.length > 0) {
      let best: DeckCardInfo | null = null;
      let bestMv = -1;
      for (const entry of main) {
        const card = info.get(entryKey(entry));
        if (!card || groupOf(card) === 'lands') continue;
        const mv = card.manaValue ?? 0;
        if (mv > bestMv) {
          bestMv = mv;
          best = entry;
        }
      }
      if (best) return `main:${entryKey(best)}`;
    }
    if (main.length > 0) return `main:${entryKey(main[0])}`;
    if (sideboard.length > 0) return `${commander ? 'commander' : 'sideboard'}:${entryKey(sideboard[0])}`;
    return null;
  }, [commander, sideboard, main, hasAnyInfo, info]);

  const activeKey = hoveredKey ?? selectedKey ?? defaultKey;
  const active = (activeKey ? cardIndex.get(activeKey) : undefined) ?? (defaultKey ? cardIndex.get(defaultKey) : undefined) ?? null;

  async function copyDeckList() {
    try {
      await navigator.clipboard.writeText(formatInspectDeckText(main, sideboard, commander));
      setCopied(true);
      if (copyTimer.current) clearTimeout(copyTimer.current);
      copyTimer.current = setTimeout(() => setCopied(false), 1800);
      notify(t('career.deckInspect.copiedToast'), t('career.deckInspect.copiedDetail', { count: totalCount }));
    } catch {
      notify(t('career.deckInspect.copyFailed'), t('career.deckInspect.copyBlocked'), 'error');
    }
  }

  function selectCard(itemKey: string) {
    setSelectedKey(itemKey);
    if (window.matchMedia('(max-width: 820px)').matches) {
      setMobilePreviewOpen(true);
    }
  }

  const noResults = mainGroups.length === 0 && commanderRows.length === 0 && sideboardRows.length === 0;
  const sideLabel = commanderRows.length === 1 ? t('career.deckInspect.commander') : t('career.deckInspect.commanders');

  function renderInspectorBody(item: SelectedCard, onClose?: () => void) {
    const { row, zone } = item;
    const card = row.card;
    const hasBack = Boolean(card?.transformable && card.secondCardFace);
    const flipped = hasBack && flippedKey === `${zone}:${row.key}`;
    const shownFace = flipped && card?.secondCardFace ? card.secondCardFace : card;
    const rules = (shownFace?.rules ?? []).map(stripMarkup).filter(Boolean);
    const zoneLabel = zone === 'commander'
      ? t('career.deckInspect.inCommander', { count: row.entry.amount })
      : zone === 'sideboard'
        ? t('career.deckInspect.inSideboard', { count: row.entry.amount })
        : t('career.deckInspect.inMain', { count: row.entry.amount });

    return (
      <>
        {onClose && (
          <button
            type="button"
            className={styles.mobilePreviewClose}
            aria-label={t('career.deckInspect.closePreview')}
            onClick={onClose}
          >
            <X size={18} aria-hidden="true" />
          </button>
        )}
        <div className={styles.inspectorCard}>
          <CardFace
            card={shownFace ?? { name: row.entry.cardName }}
            face={flipped ? 'back' : 'front'}
            size="large"
            priority="high"
          />
        </div>
        {hasBack && (
          <button
            type="button"
            className={styles.flipBtn}
            aria-pressed={flipped}
            onClick={() => setFlippedKey(flipped ? null : `${zone}:${row.key}`)}
          >
            <RotateCw size={13} aria-hidden="true" />
            {t('career.deckInspect.flipCard')}
          </button>
        )}
        <div className={styles.inspectorMeta}>
          <div className={styles.inspectorHead}>
            <h3 className={styles.inspectorName}>{shownFace?.name ?? row.entry.cardName}</h3>
            {shownFace?.manaCostLeftStr && shownFace.manaCostLeftStr.length > 0 && (
              <ManaCost cost={shownFace.manaCostLeftStr} size="sm" />
            )}
          </div>
          <span className={styles.zonePill}>{zoneLabel}</span>
          {shownFace && <p className={styles.inspectorType}>{formatTypeLine(shownFace)}</p>}
          {rules.length > 0 && (
            <ul className={styles.inspectorRules}>
              {rules.map((line, index) => (
                <li key={index}><PromptText text={line} /></li>
              ))}
            </ul>
          )}
          {shownFace?.power && shownFace?.toughness && (
            <p className={styles.inspectorPt}>{shownFace.power}/{shownFace.toughness}</p>
          )}
          {!shownFace?.power && shownFace?.loyalty && (
            <p className={styles.inspectorPt}>{shownFace.loyalty}</p>
          )}
        </div>
      </>
    );
  }

  const eagerKeys = useMemo(() => {
    const keys = new Set<string>();
    for (const group of mainGroups) {
      for (const row of group.rows) {
        if (keys.size >= 16) return keys;
        keys.add(row.key);
      }
    }
    return keys;
  }, [mainGroups]);

  return (
    <div className={styles.root} data-deck-name={deckName}>
      <section className={styles.overview}>
        <div className={styles.meta}>
          {(opponentName || archetype || resolvedColors) && (
            <div className={styles.identityRow}>
              {opponentName && <span className={styles.piloted}>{t('career.deckInspect.pilotedBy', { opponent: opponentName })}</span>}
              {archetype && <span className={styles.archetypeBadge}>{archetype}</span>}
              {resolvedColors && <Pips colors={resolvedColors} size="sm" />}
            </div>
          )}
          <div className={styles.statsRow}>
            <span className={styles.statChip}>{t('career.deckInspect.cardsCount', { count: commander ? totalCount : mainCount })}</span>
            {!commander && sideCount > 0 && (
              <span className={styles.statChip}>{t('career.deckInspect.withSideboard', { count: sideCount })}</span>
            )}
            {composition && (
              <>
                <span className={styles.statChip}>{t('career.deckInspect.creaturesStat', { count: composition.creatures })}</span>
                <span className={styles.statChip}>{t('career.deckInspect.spellsStat', { count: composition.spells })}</span>
                <span className={styles.statChip}>{t('career.deckInspect.landsStat', { count: composition.lands })}</span>
              </>
            )}
          </div>
          {tagline && <p className={styles.tagline}>{tagline}</p>}
        </div>
        {hasAnyInfo && (
          <div className={styles.curveBox}>
            <ManaCurve curve={curve} className={styles.curve} />
            {avgMana && <span className={styles.curveCaption}>{t('career.deckInspect.avgMana', { avg: avgMana })}</span>}
          </div>
        )}
      </section>

      <div className={styles.toolbar}>
        <div className={styles.viewToggle} role="group" aria-label={t('career.deckInspect.viewMode')}>
          <button
            type="button"
            className={styles.viewBtn}
            aria-pressed={view === 'visual'}
            onClick={() => setView('visual')}
          >
            <LayoutGrid size={14} aria-hidden="true" />
            {t('career.deckInspect.viewVisual')}
          </button>
          <button
            type="button"
            className={styles.viewBtn}
            aria-pressed={view === 'list'}
            onClick={() => setView('list')}
          >
            <List size={14} aria-hidden="true" />
            {t('career.deckInspect.viewList')}
          </button>
        </div>

        <div className={styles.searchWrap}>
          <Search size={14} className={styles.searchIcon} aria-hidden="true" />
          <input
            type="search"
            className={styles.searchInput}
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder={t('career.deckInspect.filterPlaceholder')}
            aria-label={t('career.deckInspect.filterPlaceholder')}
          />
          {query && (
            <button
              type="button"
              className={styles.clearBtn}
              aria-label={t('career.deckInspect.clearFilter')}
              onClick={() => setQuery('')}
            >
              <X size={14} aria-hidden="true" />
            </button>
          )}
        </div>

        <div className={styles.copyBtn}>
          <Button
            variant="quiet"
            size="sm"
            icon={copied ? <Check size={14} aria-hidden="true" /> : <ClipboardCopy size={14} aria-hidden="true" />}
            onClick={() => void copyDeckList()}
          >
            {copied ? t('career.deckInspect.copied') : t('career.deckInspect.copy')}
          </Button>
        </div>
      </div>

      <div className={styles.workspace}>
        <div className={styles.deckPane} onPointerLeave={() => setHoveredKey(null)}>
          {commanderRows.length > 0 && (
            <section className={styles.commanderBand} aria-label={sideLabel}>
              <h3 className={styles.commanderEyebrow}>{sideLabel}</h3>
              <div className={styles.commanderList}>
                {commanderRows.map((row) => {
                  const itemKey = `commander:${row.key}`;
                  const selected = (selectedKey ?? defaultKey) === itemKey;
                  const snippet = (row.card?.rules ?? []).map(stripMarkup).filter(Boolean).join(' ');
                  return (
                    <button
                      key={row.key}
                      type="button"
                      className={styles.commanderCard}
                      data-selected={selected ? 'true' : undefined}
                      onClick={() => selectCard(itemKey)}
                      onPointerEnter={() => setHoveredKey(itemKey)}
                      onFocus={() => setHoveredKey(itemKey)}
                      onBlur={() => setHoveredKey(null)}
                    >
                      <div className={styles.commanderFace}>
                        <CardFace card={row.card ?? { name: row.entry.cardName }} size="normal" priority="high" />
                      </div>
                      <div className={styles.commanderInfo}>
                        <div className={styles.commanderNameRow}>
                          <span className={styles.commanderName}>{row.entry.cardName}</span>
                          {row.card?.manaCostLeftStr && row.card.manaCostLeftStr.length > 0 && (
                            <ManaCost cost={row.card.manaCostLeftStr} size="sm" />
                          )}
                        </div>
                        {row.card && <p className={styles.commanderType}>{formatTypeLine(row.card)}</p>}
                        {snippet && <p className={styles.commanderSnippet}>{snippet}</p>}
                      </div>
                    </button>
                  );
                })}
              </div>
            </section>
          )}

          {noResults && (
            <p className={styles.emptyState}>{t('career.deckInspect.noMatches', { query: query.trim() })}</p>
          )}

          {view === 'visual' ? (
            <>
              {mainGroups.map((group) => (
                <section key={group.key} className={styles.group} aria-label={`${group.label}: ${group.count}`}>
                  <h3 className={styles.groupHead}>
                    <span>{group.label}</span>
                    <span className={styles.groupCount}>{group.count}</span>
                  </h3>
                  <ul className={styles.cardGrid}>
                    {group.rows.map((row) => {
                      const itemKey = `main:${row.key}`;
                      const selected = (selectedKey ?? defaultKey) === itemKey;
                      const priority = eagerKeys.has(row.key) ? 'eager' : 'lazy';
                      return (
                        <li key={row.key}>
                          <button
                            type="button"
                            className={styles.cardTile}
                            data-selected={selected ? 'true' : undefined}
                            aria-label={`${row.entry.amount} ${row.entry.cardName}`}
                            onClick={() => selectCard(itemKey)}
                            onPointerEnter={() => setHoveredKey(itemKey)}
                            onFocus={() => setHoveredKey(itemKey)}
                            onBlur={() => setHoveredKey(null)}
                          >
                            <CardFace card={row.card ?? { name: row.entry.cardName }} size="normal" priority={priority} />
                            {row.entry.amount > 1 && <span className={styles.qtyBadge} aria-hidden="true">×{row.entry.amount}</span>}
                          </button>
                        </li>
                      );
                    })}
                  </ul>
                </section>
              ))}
              {sideboardRows.length > 0 && (
                <section className={styles.group} aria-label={t('career.ranked.sideboard', { count: sideboardRows.reduce((s, r) => s + r.entry.amount, 0) })}>
                  <h3 className={styles.groupHead}>
                    <span>{t('career.deckList.sideboard')}</span>
                    <span className={styles.groupCount}>{sideboardRows.reduce((s, r) => s + r.entry.amount, 0)}</span>
                  </h3>
                  <ul className={styles.cardGrid}>
                    {sideboardRows.map((row) => {
                      const itemKey = `sideboard:${row.key}`;
                      const selected = (selectedKey ?? defaultKey) === itemKey;
                      return (
                        <li key={row.key}>
                          <button
                            type="button"
                            className={styles.cardTile}
                            data-selected={selected ? 'true' : undefined}
                            aria-label={`${row.entry.amount} ${row.entry.cardName}`}
                            onClick={() => selectCard(itemKey)}
                            onPointerEnter={() => setHoveredKey(itemKey)}
                            onFocus={() => setHoveredKey(itemKey)}
                            onBlur={() => setHoveredKey(null)}
                          >
                            <CardFace card={row.card ?? { name: row.entry.cardName }} size="normal" priority="lazy" />
                            {row.entry.amount > 1 && <span className={styles.qtyBadge} aria-hidden="true">×{row.entry.amount}</span>}
                          </button>
                        </li>
                      );
                    })}
                  </ul>
                </section>
              )}
            </>
          ) : (
            <div className={styles.listGroups}>
              {mainGroups.map((group) => (
                <section key={group.key} className={styles.group} aria-label={`${group.label}: ${group.count}`}>
                  <h3 className={styles.groupHead}>
                    <span>{group.label}</span>
                    <span className={styles.groupCount}>{group.count}</span>
                  </h3>
                  <ul className={styles.listItems}>
                    {group.rows.map((row) => {
                      const itemKey = `main:${row.key}`;
                      const selected = (selectedKey ?? defaultKey) === itemKey;
                      return (
                        <li key={row.key}>
                          <button
                            type="button"
                            className={styles.listRow}
                            data-selected={selected ? 'true' : undefined}
                            onClick={() => selectCard(itemKey)}
                            onPointerEnter={() => setHoveredKey(itemKey)}
                            onFocus={() => setHoveredKey(itemKey)}
                            onBlur={() => setHoveredKey(null)}
                          >
                            <span className={styles.listQty}>{row.entry.amount}</span>
                            <span className={styles.listName}>{row.entry.cardName}</span>
                            {row.card?.manaCostLeftStr && row.card.manaCostLeftStr.length > 0 && (
                              <ManaCost cost={row.card.manaCostLeftStr} size="sm" />
                            )}
                          </button>
                        </li>
                      );
                    })}
                  </ul>
                </section>
              ))}
              {sideboardRows.length > 0 && (
                <section className={styles.group} aria-label={t('career.ranked.sideboard', { count: sideboardRows.reduce((s, r) => s + r.entry.amount, 0) })}>
                  <h3 className={styles.groupHead}>
                    <span>{t('career.deckList.sideboard')}</span>
                    <span className={styles.groupCount}>{sideboardRows.reduce((s, r) => s + r.entry.amount, 0)}</span>
                  </h3>
                  <ul className={styles.listItems}>
                    {sideboardRows.map((row) => {
                      const itemKey = `sideboard:${row.key}`;
                      const selected = (selectedKey ?? defaultKey) === itemKey;
                      return (
                        <li key={row.key}>
                          <button
                            type="button"
                            className={styles.listRow}
                            data-selected={selected ? 'true' : undefined}
                            onClick={() => selectCard(itemKey)}
                            onPointerEnter={() => setHoveredKey(itemKey)}
                            onFocus={() => setHoveredKey(itemKey)}
                            onBlur={() => setHoveredKey(null)}
                          >
                            <span className={styles.listQty}>{row.entry.amount}</span>
                            <span className={styles.listName}>{row.entry.cardName}</span>
                            {row.card?.manaCostLeftStr && row.card.manaCostLeftStr.length > 0 && (
                              <ManaCost cost={row.card.manaCostLeftStr} size="sm" />
                            )}
                          </button>
                        </li>
                      );
                    })}
                  </ul>
                </section>
              )}
            </div>
          )}
        </div>

        <aside className={styles.inspector} aria-label={active?.row.entry.cardName ?? deckName}>
          {active && renderInspectorBody(active)}
        </aside>
      </div>

      {mobilePreviewOpen && active && (
        <div className={styles.mobilePreview} role="region" aria-label={active.row.entry.cardName}>
          {renderInspectorBody(active, () => setMobilePreviewOpen(false))}
        </div>
      )}
    </div>
  );
}
