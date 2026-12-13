import { useContext, useEffect, useRef, useState, type CSSProperties } from 'react';
import { printsPowerToughness } from '../../core/game/cards';
import { useCardImage } from '../../core/images/useCardImage';
import { isDecoded, markDecoded } from './imageCache';
import { showsBackFace, type CardFace as Face, type ImageSize } from '../../core/images/imageLinks';
import type { CardType, SubType } from '../../protocol/generated/views';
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

/** A picture that arrives within this long of asking for it (the disk cache) appears at once instead of fading in. */
const INSTANT_LOAD_MS = 150;

export interface CardFaceProps {
  card: StylableCard & {
    manaCostLeftStr?: string[];
    manaCost?: string;
    typeText?: string;
    power?: string;
    toughness?: string;
    rules?: string[];
    cardTypes?: CardType[];
    subTypes?: SubType[];
    tapped?: boolean;
  };
  /** 'front' is the face the card shows (its back when transformed); 'back' asks for the back face */
  face?: Face;
  size?: ImageSize;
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
  const painted = !hidden && paintedArt && face !== 'back' ? card.paintedLand : undefined;
  // a card style worn on this card (capsule machines, cardStyles.ts): full-art or framed treatment with finish
  const wornStyle = useResolvedCardStyle(printed, asPrinted);
  const activeStyle = !hidden && face !== 'back' && !showsBackFace(card) && !painted
    ? (treatmentOverride === undefined ? wornStyle : treatmentOverride ?? undefined)
    : undefined;
  const styled = activeStyle?.art;
  const isTapped = tapped ?? Boolean(printed.tapped);
  const printing = useCardImage(hidden || painted || styled ? null : card, face === 'back' || showsBackFace(card) ? 'back' : 'front', size);
  const src = styled ?? painted ?? printing;
  const [loadedSrc, setLoadedSrc] = useState<string | null>(null);
  // the picture that fades in: only one that kept the card waiting
  const [fadedSrc, setFadedSrc] = useState<string | null>(null);
  const askedAt = useRef<{ src: string; at: number } | null>(null);
  const [failedSrc, setFailedSrc] = useState<string | null>(null);
  const [retries, setRetries] = useState<{ src: string; count: number } | null>(null);
  const retryCount = retries && retries.src === src ? retries.count : 0;
  useEffect(() => {
    if (failedSrc === null || failedSrc !== src || retryCount >= RETRY_DELAYS_MS.length) return;
    const timer = setTimeout(() => {
      setRetries({ src: failedSrc, count: retryCount + 1 });
      setFailedSrc(null);
    }, RETRY_DELAYS_MS[retryCount]);
    return () => clearTimeout(timer);
  }, [failedSrc, src, retryCount]);
  const showImage = typeof src === 'string' && src !== failedSrc;
  // a picture decoded earlier this session shows on the first frame: no text-frame flash when a card changes zone
  const loaded = showImage && (loadedSrc === src || isDecoded(src));
  useEffect(() => {
    if (showImage && !loaded && askedAt.current?.src !== src) askedAt.current = { src, at: performance.now() };
  }, [showImage, loaded, src]);
  const name = card.displayName ?? card.name ?? '';

  return (
    <div
      className={[styles.sleeve, activeStyle?.layers.fg ? 'popout-hover' : '', className ?? ''].join(' ')}
      style={{ ...(sleeve ? { '--sleeve': sleeve } : {}), ...style } as CSSProperties}
      data-loaded={loaded || undefined}
      data-fade={(loaded && fadedSrc === src) || undefined}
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
              // with a picture on its way the text frame waits a moment: a picture that arrives soon never flashes it
              <div className={[styles.frame, src === null || showImage ? styles.late : ''].join(' ')} aria-hidden={showImage ? true : undefined}>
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
            {showImage && (
              <img
                // a new element for each retry, so the browser asks again
                key={retryCount}
                className={styles.image}
                src={src}
                alt={name}
                // a picture the browser already has shows on this frame; the rest wait their turn on screen
                loading={loaded ? 'eager' : 'lazy'}
                decoding={loaded ? 'auto' : 'async'}
                draggable={false}
                onLoad={() => {
                  markDecoded(src);
                  const asked = askedAt.current;
                  if (asked?.src === src && performance.now() - asked.at >= INSTANT_LOAD_MS) setFadedSrc(src);
                  setLoadedSrc(src);
                }}
                onError={() => setFailedSrc(src)}
              />
            )}
            {showImage && painted && <span className={styles.landBand} aria-hidden="true"><span>{name}</span></span>}
            {showImage && activeStyle && !activeStyle.framed && (
              <span className={styles.styleOverlay} aria-hidden="true">
                <span className={styles.stylePlate}>
                  <span className={styles.styleName}>{name}</span>
                  <ManaCost cost={card.manaCostLeftStr ?? card.manaCost} size="sm" />
                </span>
                {card.typeText && <span className={styles.styleType}>{card.typeText}</span>}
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
      {showArt && <img className={styles.backArt} src={art} alt="" draggable={false} onError={() => setFailed(art)} />}
    </div>
  );
}
