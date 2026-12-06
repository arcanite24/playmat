import { formatRules } from '../../core/decks/formats';
import type { MetaDeck } from '../../core/decks/metaDecks';
import { useT } from '../i18n';
import { writeJson } from '../stores/persist';
import { META_DECK_KEY, META_FORMAT_KEY } from './HomeScreen';
import styles from './HomeScreen.module.css';

/** Home's format deck mode: the pool and optional chosen list for the player, kept in this browser. */
export default function MetaFormatPicker({ formats, value, decks, deckFile, disabled, onChange, onDeckChange }: {
  formats: string[];
  value: string | null;
  decks: readonly MetaDeck[];
  deckFile: string | null;
  disabled: boolean;
  onChange(format: string): void;
  onDeckChange(file: string | null): void;
}) {
  const t = useT();
  return (
    <>
      <label className={styles.metaFormat}>
        <span>{t('solo.metaDeck.format')}</span>
        <select
          value={value ?? ''}
          disabled={disabled || formats.length === 0}
          onChange={(event) => {
            onChange(event.target.value);
            writeJson(META_FORMAT_KEY, event.target.value);
            onDeckChange(null);
            writeJson(META_DECK_KEY, null);
          }}
        >
          {formats.map((format) => <option key={format} value={format}>{formatRules(format).label}</option>)}
        </select>
      </label>
      <label className={styles.metaFormat}>
        <span>{t('solo.metaDeck.deck')}</span>
        <select
          value={deckFile ?? ''}
          disabled={disabled || decks.length === 0}
          onChange={(event) => {
            const next = event.target.value || null;
            onDeckChange(next);
            writeJson(META_DECK_KEY, next);
          }}
        >
          <option value="">{t('solo.metaDeck.randomDeck')}</option>
          {decks.map((deck) => <option key={deck.file} value={deck.file}>{deck.name}</option>)}
        </select>
      </label>
      <p className={styles.modeNote}>{t(deckFile ? 'solo.metaDeck.pickedNote' : 'solo.metaDeck.note')}</p>
    </>
  );
}
