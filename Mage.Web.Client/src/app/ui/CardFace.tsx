import { useContext, useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from 'react';
import { printsPowerToughness, typeLine } from '../../core/game/cards';
import { useCardImage } from '../../core/images/useCardImage';
import { decodeImageNow, isDecoded, markDecoded, resolveDecodedFallback, warmStyleLayers } from './imageCache';
import { showsBackFace, type CardFace as Face, type ImageSize } from '../../core/images/imageLinks';
import type { CardType, SubType, SuperType } from '../../protocol/generated/views';
import { useT } from '../i18n';
import { ManaCost } from './ManaCost';
import { cardBackOf } from './cardBack';
import { useCosmetics } from './cosmeticsCatalog';
import { sleeveBackOf } from './sleeveArt';
import { LandStyleContext, landStylist, styledLand, type StylableCard } from './landStyles';
import { styledToken, TokenArtContext } from './tokenArt';
import { useResolvedCardStyle } from './cardStyles';
import { CardTreatmentOverlay, PopoutOverhang } from './cardTreatments/CardTreatmentOverlay';
import type { ResolvedCardStyle } from './cardTreatments/types';
import { useSettings } from '../stores/settings';
import styles from './CardFace.module.css';

/**
 * Waits before loading a picture that failed again: a passing CDN or proxy error (Scryfall once refused every uncached
 * picture for an hour) must not leave cards blank for the rest of the match. After the last one the text frame stays.
 */
const RETRY_DELAYS_MS = [2_000, 10_000, 30_000, 60_000, 120_000, 300_000];

/** A picture that arrives within this long of asking for it (SW or HTTP disk cache) appears at once instead of fading in. */
const INSTANT_LOAD_MS = 180;

export type CardImagePriority = 'high' | 'eager' | 'lazy';

export interface CardFaceProps {
  card: StylableCard & {
    manaCostLeftStr?: string[];
    manaCost?: string;
    typeText?: string;
    power?: string;
    toughness?: string;
    rules?: string[];
    superTypes?: SuperType[];
    cardTypes?: CardType[];
    subTypes?: SubType[];
    tapped?: boolean;
  };
  /** 'front' is the face the card shows (its back when transformed); 'back' asks for the back face */
  face?: Face;
  size?: ImageSize;
  /**
   * Fetch/loading priority:
   * - 'high': single active hero card (Zoom, Detail, Inspect, Preview) -> loading="eager" + fetchPriority="high"
   * - 'eager' (default): visible game and binder cards -> loading="eager" (never delayed by layout lazy-loading)
   * - 'lazy': below-the-fold cards in long scrollable grids -> loading="lazy"
   */
  priority?: CardImagePriority;
  /** sleeve color; the deck's sleeves frame every card the player owns */
  sleeve?: string;
  /** show the back of the card (hidden information) */
  hidden?: boolean;
  /** draw the printed card even when its player wears a card style for it */
  printed?: boolean;
  /** optional explicit treatment override (used by previews, Atelier Lab, and Booster Fun foil cards) */
  treatmentOverride?: ResolvedCardStyle | null;
  /** optional explicit tapped state for light-angle shading when card.tapped isn't present */
  tapped?: boolean;
  /** optional entrance flourish on mount (ETB / reveal) */
  entering?: boolean;
  className?: string;
  style?: CSSProperties;
}

/**
 * A card at real proportions, in its sleeve. While the picture loads (or when there is none) a printed text frame
 * with name, cost and type keeps the card readable and the layout stable.
 */
export function CardFace({
  card: printed,
  face = 'front',
  size = 'normal',
  priority = 'eager',
  sleeve,
  hidden,
  printed: asPrinted,
  treatmentOverride,
  tapped,
  entering,
  className,
  style,
}: CardFaceProps) {
  const t = useT();
  // in a match, a basic land shows its player's land style (landStyles.ts); everywhere else the context is empty
  const landStyleOf = useContext(LandStyleContext);
  const stylist = landStyleOf ? landStylist(printed) : undefined;
  const landed = stylist ? styledLand(printed, landStyleOf!(stylist)) : printed;
  // ...and a token its player's chosen picture (tokenArt.ts)
  const tokenArtOf = useContext(TokenArtContext);
  const tokenPlayer = tokenArtOf ? landStylist(printed) : undefined;
  const card = tokenPlayer ? styledToken(landed, tokenArtOf!(tokenPlayer)) : landed;
  // a painted land style's own card (with painted art on) takes the place of the printing's picture
  const paintedArt = useSettings((state) => state.settings.paintedArt);
  // a card style worn on this card (capsule machines, cardStyles.ts): full-art or framed treatment with finish
  const wornStyle = useResolvedCardStyle(printed, asPrinted);
  const uploaded = (treatmentOverride === undefined ? wornStyle : treatmentOverride)?.custom;
  // ...unless its player uploaded a picture for that very land
  const painted = !hidden && paintedArt && face !== 'back' && !uploaded ? card.paintedLand : undefined;
  const activeStyle = !hidden && face !== 'back' && !showsBackFace(card) && !painted
    ? (treatmentOverride === undefined ? wornStyle : treatmentOverride ?? undefined)
    : undefined;
  const styled = activeStyle?.art;
  // an uploaded picture has no text of its own, so the type is always drawn on it
  const styleType = card.typeText ?? (activeStyle?.custom ? typeLine(card) : undefined);
  const isTapped = tapped ?? Boolean(printed.tapped);
  const resolvedFace: Face = face === 'back' || showsBackFace(card) ? 'back' : 'front';
  const printing = useCardImage(hidden || painted || styled ? null : card, resolvedFace, size);
  const targetSrc = styled ?? painted ?? printing;

  // Identity of this card+face so a mounted CardFace changing sizes (e.g., permanent resizing across 140px, or
  // toggling a card style) retains its previous decoded image while the new one decodes, without ever keeping a
  // stale image from a different card.
  const cardIdentity = `${card.expansionSetCode ?? card.setCode ?? ''}:${card.cardNumber ?? ''}:${card.name ?? ''}:${resolvedFace}`;

  // Synchronous check for another already-decoded resolution of this exact card+face:
  // - equal/higher res (e.g. hand `normal` for battlefield `small`) satisfies immediately at zero network cost
  // - lower res (e.g. binder `normal` for hover `large`) paints immediately on frame 0 while `targetSrc` decodes
  const fallbackMatch = !hidden && !painted && !styled
    ? resolveDecodedFallback(card, resolvedFace, size)
    : null;

  const [loadedEntry, setLoadedEntry] = useState<{ identity: string; src: string } | null>(null);
  // the picture that fades in: only a cold-loaded one that kept the card waiting
  const [fadedSrc, setFadedSrc] = useState<string | null>(null);
  const askedAt = useRef<{ src: string; at: number } | null>(null);
  const imgRef = useRef<HTMLImageElement | null>(null);
  const [failedSrc, setFailedSrc] = useState<string | null>(null);
  const [retries, setRetries] = useState<{ src: string; count: number } | null>(null);
  const retryCount = retries && retries.src === targetSrc ? retries.count : 0;

  useEffect(() => {
    if (failedSrc === null || failedSrc !== targetSrc || retryCount >= RETRY_DELAYS_MS.length) return;
    const timer = setTimeout(() => {
      setRetries({ src: failedSrc, count: retryCount + 1 });
      setFailedSrc(null);
    }, RETRY_DELAYS_MS[retryCount]);
    return () => clearTimeout(timer);
  }, [failedSrc, targetSrc, retryCount]);

  // Warm Atelier style layers in the background so hovering/inspecting treated cards has zero texture pop-in
  useEffect(() => {
    if (activeStyle) warmStyleLayers(activeStyle, 'low');
  }, [activeStyle]);

  const targetReady = typeof targetSrc === 'string'
    && targetSrc !== failedSrc
    && ((loadedEntry?.identity === cardIdentity && loadedEntry.src === targetSrc) || isDecoded(targetSrc));

  const previousDecoded = loadedEntry?.identity === cardIdentity && isDecoded(loadedEntry.src)
    ? loadedEntry.src
    : null;

  // Choose the URL to display right now:
  // 1. If an equal/higher-res image is already decoded, show it directly (no downgrade fetch).
  // 2. If targetSrc is already decoded, show targetSrc directly.
  // 3. If a lower-res fallback or previous decoded image of this same card exists, keep showing it at opacity 1
  //    while targetSrc decodes off-main-thread, then swap atomically with zero flash!
  // 4. Otherwise (true cold miss), render targetSrc directly in the <img>.
  let displaySrc: string | null | undefined;
  let upgradingTarget: string | null = null;
  if (fallbackMatch?.sufficient) {
    displaySrc = fallbackMatch.src;
  } else if (targetReady) {
    displaySrc = targetSrc;
  } else if (fallbackMatch) {
    displaySrc = fallbackMatch.src;
    if (typeof targetSrc === 'string' && targetSrc !== failedSrc && targetSrc !== fallbackMatch.src) {
      upgradingTarget = targetSrc;
    }
  } else if (previousDecoded && typeof targetSrc === 'string' && targetSrc !== failedSrc && targetSrc !== previousDecoded) {
    displaySrc = previousDecoded;
    upgradingTarget = targetSrc;
  } else {
    displaySrc = targetSrc;
  }

  // Upgrade off-main-thread while keeping the instant fallback or previous image crisp at opacity 1
  useEffect(() => {
    if (!upgradingTarget) return;
    let cancelled = false;
    const target = upgradingTarget;
    void decodeImageNow(target, priority === 'high' ? 'high' : 'auto').then((ok) => {
      if (cancelled) return;
      if (ok) setLoadedEntry({ identity: cardIdentity, src: target });
    });
    return () => {
      cancelled = true;
    };
  }, [upgradingTarget, cardIdentity, priority]);

  const validDisplaySrc = typeof displaySrc === 'string' && displaySrc !== failedSrc ? displaySrc : null;
  const showImage = validDisplaySrc !== null;
  const loaded = validDisplaySrc !== null && (
    (loadedEntry?.identity === cardIdentity && loadedEntry.src === validDisplaySrc)
    || isDecoded(validDisplaySrc)
  );

  // Catch synchronous HTTP/SW cache hits before the browser paints so they never flash a single blank frame
  useLayoutEffect(() => {
    if (!validDisplaySrc || loaded) return;
    const img = imgRef.current;
    if (!img || !img.complete || img.naturalWidth <= 0) return;
    markDecoded(validDisplaySrc);
    let cancelled = false;
    queueMicrotask(() => {
      if (!cancelled) setLoadedEntry({ identity: cardIdentity, src: validDisplaySrc });
    });
    return () => {
      cancelled = true;
    };
  }, [validDisplaySrc, loaded, cardIdentity]);

  useEffect(() => {
    if (showImage && !loaded && typeof displaySrc === 'string' && askedAt.current?.src !== displaySrc) {
      askedAt.current = { src: displaySrc, at: performance.now() };
    }
  }, [showImage, loaded, displaySrc]);

  const name = card.displayName ?? card.name ?? '';
  const imgLoading = loaded || priority !== 'lazy' ? 'eager' : 'lazy';
  const imgDecoding = loaded || priority === 'high' ? 'sync' : 'async';
  const fetchPriorityProp = priority === 'high' && !loaded ? ({ fetchPriority: 'high' } as const) : {};

  return (
    <div
      className={[styles.sleeve, activeStyle?.layers.fg ? 'popout-hover' : '', className ?? ''].join(' ')}
      style={{ ...(sleeve ? { '--sleeve': sleeve } : {}), ...style } as CSSProperties}
      data-loaded={loaded || undefined}
      data-fade={(loaded && fadedSrc === displaySrc) || undefined}
      data-back={hidden || undefined}
      data-treatment={activeStyle?.treatment}
      data-finish={activeStyle?.finish}
    >
      <div className={styles.card}>
        {hidden ? (
          <CardBack sleeve={sleeve} label={t('ui.hiddenCard')} />
        ) : (
          <>
            {!loaded && (
              // with a picture on its way the text frame waits briefly: a cached picture never flashes it
              <div className={[styles.frame, targetSrc === null || showImage ? styles.late : ''].join(' ')} aria-hidden={showImage ? true : undefined}>
                <div className={styles.titleBar}>
                  <span className={styles.name}>{name}</span>
                  <ManaCost cost={card.manaCostLeftStr ?? card.manaCost} size="sm" />
                </div>
                <div className={styles.art} />
                {card.typeText && <div className={styles.typeLine}>{card.typeText}</div>}
                {printsPowerToughness(card) && (
                  <div className={styles.pt}>{card.power}/{card.toughness}</div>
                )}
              </div>
            )}
            {showImage && typeof displaySrc === 'string' && (
              <img
                ref={imgRef}
                // a new element for each retry, so the browser asks again
                key={retryCount}
                className={styles.image}
                src={displaySrc}
                alt={name}
                loading={imgLoading}
                decoding={imgDecoding}
                draggable={false}
                {...fetchPriorityProp}
                onLoad={(event) => {
                  const loadedUrl = displaySrc;
                  const img = event.currentTarget;
                  const finish = () => {
                    if (imgRef.current !== img) return;
                    markDecoded(loadedUrl);
                    const asked = askedAt.current;
                    if (asked?.src === loadedUrl && performance.now() - asked.at >= INSTANT_LOAD_MS) {
                      setFadedSrc(loadedUrl);
                    }
                    setLoadedEntry({ identity: cardIdentity, src: loadedUrl });
                  };
                  if (!isDecoded(loadedUrl) && typeof img.decode === 'function') {
                    void img.decode().catch(() => undefined).then(finish);
                  } else {
                    finish();
                  }
                }}
                onError={() => setFailedSrc(displaySrc)}
              />
            )}
            {showImage && painted && <span className={styles.landBand} aria-hidden="true"><span>{name}</span></span>}
            {showImage && activeStyle && !activeStyle.framed && (
              <span className={styles.styleOverlay} aria-hidden="true">
                <span className={styles.stylePlate}>
                  <span className={styles.styleName}>{name}</span>
                  <ManaCost cost={card.manaCostLeftStr ?? card.manaCost} size="sm" />
                </span>
                {styleType && <span className={styles.styleType}>{styleType}</span>}
                {printsPowerToughness(card) && <span className={styles.stylePt}>{card.power}/{card.toughness}</span>}
              </span>
            )}
            {showImage && activeStyle && (
              <CardTreatmentOverlay
                finish={activeStyle.finish}
                layers={activeStyle.layers}
                tapped={isTapped}
                entering={entering}
              />
            )}
          </>
        )}
      </div>
      {!hidden && showImage && activeStyle?.layers.fg && (
        <PopoutOverhang src={activeStyle.layers.fg} bleed={activeStyle.layers.popoutBleed} />
      )}
    </div>
  );
}

/** The back: a Career sleeve's painted back, the chosen back (Playmat's or the classic one), or the printed weave (see cardBackOf). */
function CardBack({ sleeve, label }: { sleeve: string | undefined; label: string }) {
  const paintedArt = useSettings((state) => state.settings.paintedArt);
  const back = useSettings((state) => state.settings.cardBack);
  useCosmetics((state) => state.byKey);
  const art = cardBackOf(sleeveBackOf(sleeve), { paintedArt, back });
  const [failed, setFailed] = useState<string | null>(null);
  const showArt = art && art !== failed;
  return (
    <div
      className={styles.back}
      aria-label={label}
      role="img"
      data-art={showArt ? '' : undefined}
    >
      {showArt && (
        <img
          className={styles.backArt}
          src={art}
          alt=""
          loading="eager"
          decoding={isDecoded(art) ? 'sync' : 'async'}
          draggable={false}
          onLoad={() => markDecoded(art)}
          onError={() => setFailed(art)}
        />
      )}
    </div>
  );
}
