import { ImagePlus, Trash2 } from 'lucide-react';
import { useEffect, useId, useRef, useState } from 'react';
import type { CardView } from '../../protocol/generated/views';
import { cardCrop, cardPicture, MAX_FILE_BYTES, MIN_WIDTH, PICTURE_TYPES, toBase64 } from '../../core/images/cardArtFile';
import { registerMessages, useT } from '../i18n';
import en from '../i18n/en/cardArt';
import { cardArtUrl, removeCardArt, uploadCardArt, useMyCardArt } from '../stores/cardArt';
import { useSession } from '../stores/session';
import { Button } from '../ui/Button';
import { CardFace } from '../ui/CardFace';
import { customCardStyle } from '../ui/cardStyles';
import { Dialog } from '../ui/Dialog';
import styles from './CardArtDialog.module.css';

registerMessages(en);

export interface CardArtTarget {
  /** the card's English name: every printing of it shows the picture */
  name: string;
  card?: CardView;
}

/** The player's own picture for a card: choose a file, say what it is, see it on the card, keep it or take it off. */
export function CardArtDialog({ target, onClose }: { target: CardArtTarget | null; onClose(): void }) {
  const t = useT();
  return (
    <Dialog
      open={target !== null}
      onOpenChange={(open) => !open && onClose()}
      title={target ? t('decks.art.title', { name: target.name }) : ''}
      description={t('decks.art.lead')}
      width="lg"
    >
      {target && <CardArtEditor key={target.name} target={target} onClose={onClose} />}
    </Dialog>
  );
}

function CardArtEditor({ target, onClose }: { target: CardArtTarget; onClose(): void }) {
  const t = useT();
  const group = useId();
  const serverUrl = useSession((state) => state.serverUrl);
  const mine = useMyCardArt();
  const current = mine && Object.hasOwn(mine, target.name) ? mine[target.name] : undefined;
  const [source, setSource] = useState<ImageBitmap | null>(null);
  const [position, setPosition] = useState(0.5);
  const [picked, setPicked] = useState<{ blob: Blob; url: string } | null>(null);
  const [full, setFull] = useState(current?.fullCard === true);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [dropping, setDropping] = useState(false);
  const input = useRef<HTMLInputElement | null>(null);

  // the picture as it will be kept, made again when it slides; a slower older one doesn't replace a newer one
  useEffect(() => {
    if (!source) return;
    let stale = false;
    void cardPicture(source, position).catch(() => null).then((blob) => {
      if (stale) return;
      if (blob) setPicked({ blob, url: URL.createObjectURL(blob) });
      else setError(t('decks.art.unreadable'));
    });
    return () => {
      stale = true;
    };
  }, [source, position, t]);
  useEffect(() => () => {
    if (picked) URL.revokeObjectURL(picked.url);
  }, [picked]);
  useEffect(() => () => source?.close(), [source]);

  async function choose(file: File | undefined) {
    if (!file) return;
    setError(null);
    if (file.size > MAX_FILE_BYTES) {
      setError(t('decks.art.tooBig'));
      return;
    }
    try {
      const bitmap = await createImageBitmap(file);
      if (cardCrop(bitmap.width, bitmap.height).width < MIN_WIDTH) {
        bitmap.close();
        setError(t('decks.art.tooSmall', { width: MIN_WIDTH }));
        return;
      }
      setPosition(0.5);
      setSource(bitmap);
    } catch {
      setError(t('decks.art.unreadable'));
    }
  }

  async function run(work: () => Promise<void>) {
    setBusy(true);
    setError(null);
    try {
      await work();
      onClose();
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
    } finally {
      setBusy(false);
    }
  }

  const slides = source ? cardCrop(source.width, source.height).slides : null;
  const shown = picked?.url ?? (current?.picture ? cardArtUrl(current.picture, serverUrl) : null);

  return (
    <div className={styles.editor}>
      <div
        className={[styles.preview, dropping ? styles.dropping : ''].join(' ')}
        onDragOver={(event) => {
          event.preventDefault();
          setDropping(true);
        }}
        onDragLeave={() => setDropping(false)}
        onDrop={(event) => {
          event.preventDefault();
          setDropping(false);
          void choose(event.dataTransfer.files[0]);
        }}
      >
        <CardFace
          card={target.card ?? { name: target.name }}
          size="large"
          priority="high"
          printed={!shown}
          treatmentOverride={shown ? customCardStyle(shown, full) : null}
        />
      </div>
      <div className={styles.controls}>
        <input
          ref={input}
          type="file"
          accept={PICTURE_TYPES}
          className="visually-hidden"
          tabIndex={-1}
          aria-label={t('decks.art.choose')}
          onChange={(event) => {
            void choose(event.target.files?.[0]);
            event.target.value = '';
          }}
        />
        <Button variant={picked ? 'print' : 'decision'} icon={<ImagePlus size={16} />} onClick={() => input.current?.click()} disabled={busy}>
          {shown ? t('decks.art.chooseOther') : t('decks.art.choose')}
        </Button>
        <p className={styles.note}>{t('decks.art.hint')}</p>
        {picked && (
          <fieldset className={styles.kinds}>
            <legend>{t('decks.art.what')}</legend>
            {[false, true].map((value) => (
              <label key={String(value)} className={styles.kind}>
                <input type="radio" name={group} checked={full === value} onChange={() => setFull(value)} />
                <span>
                  <b>{t(value ? 'decks.art.full' : 'decks.art.artwork')}</b>
                  <small>{t(value ? 'decks.art.fullDetail' : 'decks.art.artworkDetail')}</small>
                </span>
              </label>
            ))}
          </fieldset>
        )}
        {slides && (
          <label className={styles.slide}>
            <span>{t(slides === 'x' ? 'decks.art.slideX' : 'decks.art.slideY')}</span>
            <input type="range" min={0} max={100} value={Math.round(position * 100)} onChange={(event) => setPosition(Number(event.target.value) / 100)} />
          </label>
        )}
        <p className={styles.note}>{t('decks.art.everyone')}</p>
        {error && <p className={styles.error} role="alert">{error}</p>}
        <div className={styles.actions}>
          {picked && (
            <Button variant="decision" busy={busy} onClick={() => void run(async () => uploadCardArt(target.name, await toBase64(picked.blob), full))}>
              {t('decks.art.save')}
            </Button>
          )}
          {current && (
            <Button variant="quiet" icon={<Trash2 size={16} />} busy={busy} onClick={() => void run(() => removeCardArt(target.name))}>
              {t('decks.art.remove')}
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}
