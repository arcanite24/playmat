import { useState } from 'react';
import type { CardImageRef } from '../../core/images/imageLinks';
import { Art } from '../career/Art';
import { MatPrint as CardPrint } from '../ui/MatPrint';
import { playmatFit, type MatCloth, type PlaymatFit } from './playmats';
import styles from './MatPrint.module.css';

/**
 * While mat art is enabled: an equipped Career painting or circular medallion, or the deck print when painted art
 * is off or unavailable. A card the player picked for their mat (Settings: mat art, a card) wins over the painting;
 * the cloth keeps its colours.
 */
export function MatPrint({ cloth, card, enabled, chosenCard = false }: {
  cloth: MatCloth | null | undefined;
  card: CardImageRef | null;
  enabled: boolean;
  chosenCard?: boolean;
}) {
  const [detected, setDetected] = useState<{ id: string; fit: PlaymatFit } | null>(null);
  if (!enabled) return null;
  const fallback = <CardPrint card={card} />;
  if (!(cloth?.career && !(chosenCard && card))) return fallback;
  const fit = detected && detected.id === cloth.id ? detected.fit : playmatFit(cloth.id);
  return (
    <Art
      kind="playmat"
      id={cloth.id}
      size={fit === 'emblem' ? 640 : 1600}
      className={fit === 'emblem' ? styles.emblem : styles.scene}
      fallback={fallback}
      onLoad={(event) => {
        const next = playmatFit(cloth.id, event.currentTarget.naturalWidth, event.currentTarget.naturalHeight);
        setDetected((current) => (current && current.id === cloth.id && current.fit === next ? current : { id: cloth.id, fit: next }));
      }}
    />
  );
}
