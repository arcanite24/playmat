import { Layers, ZoomIn } from 'lucide-react';
import { useState } from 'react';
import type { CardView } from '../../protocol/generated/views';
import { stripMarkup } from '../../core/game/prompt';
import { CardFace } from '../ui/CardFace';
import { useResolvedCardStyle } from '../ui/cardStyles';
import { InteractiveCardStage } from '../ui/cardTreatments/InteractiveCardStage';
import { FINISH_LABELS, TREATMENT_LABELS } from '../ui/cardTreatments/types';
import { Dialog } from '../ui/Dialog';
import { PromptText } from '../ui/PromptText';
import styles from './DeckBuilder.module.css';

function typeLine(card: CardView): string {
  const words = (list: readonly string[] | undefined) => (list ?? []).map((word) => word.charAt(0) + word.slice(1).toLowerCase().replace(/_/g, ' '));
  const left = [...words(card.superTypes), ...words(card.cardTypes)].join(' ');
  const right = words(card.subTypes as string[] | undefined).join(' ');
  return right ? `${left} \u2014 ${right}` : left;
}

/**
 * A card in the binder, up close (#250): the picture large, both faces of a double-faced card, and its rules as text,
 * for reading what the hover preview is too quick or too small for. Styled cards render with WebGL2 3D tilt.
 */
export function CardInspect({ card, onClose }: { card: CardView | null; onClose(): void }) {
  const [inspectState, setInspectState] = useState<{ key: string | null; printed: boolean; exploded: boolean }>({
    key: null,
    printed: false,
    exploded: false,
  });
  const cardKey = card?.name ?? null;
  const asPrinted = inspectState.key === cardKey ? inspectState.printed : false;
  const exploded = inspectState.key === cardKey ? inspectState.exploded : false;

  const patchState = (patch: Partial<{ printed: boolean; exploded: boolean }>) => {
    setInspectState({
      key: cardKey,
      printed: patch.printed ?? asPrinted,
      exploded: patch.exploded ?? exploded,
    });
  };

  const back = card?.transformable ? card.secondCardFace : undefined;
  const faces = card ? [card, ...(back ? [back] : [])] : [];
  const wornStyle = useResolvedCardStyle(card ?? undefined, false);
  const showInteractiveShader = Boolean(
    wornStyle
    && !asPrinted
    && (wornStyle.framed || wornStyle.finish !== 'matte' || wornStyle.layers.fg),
  );
  const hasLayers = Boolean(wornStyle?.layers.fg || wornStyle?.layers.bg || wornStyle?.layers.frame);

  return (
    <Dialog open={!!card} onOpenChange={(open) => { if (!open) onClose(); }} title={card?.name ?? ''} width="lg">
      {card && (
        <div className={styles.inspect}>
          <div className={styles.inspectColumn}>
            <div className={styles.inspectFaces}>
              {showInteractiveShader && wornStyle ? (
                <InteractiveCardStage
                  cardStyle={wornStyle}
                  name={card.name ?? ''}
                  mode="interactive"
                  exploded={exploded}
                  className={styles.inspectFace}
                />
              ) : (
                <CardFace card={card} size="large" priority="high" printed={asPrinted} className={styles.inspectFace} />
              )}
              {back && <CardFace card={back} face="back" size="large" priority="high" className={styles.inspectFace} />}
            </div>
            {wornStyle && (
              <div className={styles.inspectMeta}>
                {showInteractiveShader && (
                  <span className={styles.inspectBadge}>
                    {TREATMENT_LABELS[wornStyle.treatment]} · {FINISH_LABELS[wornStyle.finish]}
                  </span>
                )}
                <div className={styles.inspectActions}>
                  {showInteractiveShader && hasLayers && (
                    <button
                      type="button"
                      className={styles.inspectActionBtn}
                      aria-pressed={exploded}
                      onClick={() => patchState({ exploded: !exploded })}
                    >
                      <Layers size={14} aria-hidden="true" />
                      {exploded ? 'Collapse 3D' : 'Explode 3D'}
                    </button>
                  )}
                  <button
                    type="button"
                    className={styles.inspectActionBtn}
                    aria-pressed={asPrinted}
                    onClick={() => patchState({ printed: !asPrinted, exploded: false })}
                  >
                    {asPrinted ? 'Show card style' : 'Show printed card'}
                  </button>
                </div>
              </div>
            )}
          </div>
          <div className={styles.inspectText}>
            {faces.map((face, index) => {
              const rules = (face.rules ?? []).map(stripMarkup).filter(Boolean);
              const type = typeLine(face);
              return (
                <section key={index}>
                  {faces.length > 1 && <h3>{face.name}</h3>}
                  {type && <p className={styles.inspectType}>{type}</p>}
                  {rules.length > 0 && <ul>{rules.map((line, at) => <li key={at}><PromptText text={line} /></li>)}</ul>}
                  {face.power && face.toughness && <p className={styles.inspectType}>{face.power}/{face.toughness}</p>}
                </section>
              );
            })}
          </div>
        </div>
      )}
    </Dialog>
  );
}

/** The magnifier on a binder card that opens it up close; the card itself still adds (click) and removes (right-click). */
export function InspectButton({ card, label, onInspect }: { card: CardView; label: string; onInspect(card: CardView): void }) {
  return (
    <button type="button" className={styles.inspectButton} aria-label={label} title={label} onClick={() => onInspect(card)}>
      <ZoomIn size={16} aria-hidden="true" />
    </button>
  );
}
