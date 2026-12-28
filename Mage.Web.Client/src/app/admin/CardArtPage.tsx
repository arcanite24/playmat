import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Search, Trash2 } from 'lucide-react';
import { useState, type FormEvent } from 'react';
import type { CardArt } from '../../protocol/generated/views';
import { cardArtUrl } from '../stores/cardArt';
import { useSession } from '../stores/session';
import { Button } from '../ui/Button';
import { Field } from '../ui/Field';
import type { AdminApi } from './AdminScreen';
import { describeAge, formatBytes } from './adminFormat';
import { ConfirmAction } from './ConfirmAction';
import styles from './AdminScreen.module.css';
import page from './CardArtPage.module.css';

/** The pictures players uploaded for their cards, newest first, to look through and take down. */
export function CardArtPage({ api }: { api: AdminApi }) {
  const client = useQueryClient();
  const serverUrl = useSession((state) => state.serverUrl);
  const [name, setName] = useState('');
  const [account, setAccount] = useState('');
  const [removing, setRemoving] = useState<CardArt | null>(null);
  const uploads = useQuery({ queryKey: ['admin', 'cardArt', account], queryFn: () => api.adminCardArt(account || null), refetchInterval: 60_000 });
  function search(event: FormEvent) {
    event.preventDefault();
    setAccount(name.trim());
  }
  return (
    <div className={styles.block}>
      <form className={styles.inline} onSubmit={search}>
        <Field label="Account" value={name} placeholder="Everyone" onChange={(event) => setName(event.target.value)} />
        <Button type="submit" size="sm" icon={<Search size={14} />}>Show</Button>
      </form>
      <p className={styles.quiet}>The newest 500 pictures players uploaded for their cards. Everyone at a table sees them. To turn uploads off, use Card art in Settings.</p>
      {uploads.error && <p className={styles.error}>{String(uploads.error)}</p>}
      {uploads.data?.length === 0 && <p className={styles.quiet}>{account ? `${account} has no pictures.` : 'Nobody has uploaded a picture.'}</p>}
      {removing && (
        <ConfirmAction
          key={`${removing.account}|${removing.card}`}
          title={`Remove ${removing.account}\u2019s ${removing.card}`}
          what="Their card goes back to its printed picture for everyone. They can upload another one, so lock the account if it keeps happening."
          confirmLabel="Remove the picture"
          onCancel={() => setRemoving(null)}
          onConfirm={async (reason) => {
            await api.adminCardArtRemove(removing.account!, removing.card!, reason);
            setRemoving(null);
            await client.invalidateQueries({ queryKey: ['admin', 'cardArt'] });
          }}
        />
      )}
      <ul className={page.grid}>
        {(uploads.data ?? []).map((art) => (
          <li key={`${art.account}|${art.card}`} className={page.item}>
            <img src={cardArtUrl(art.picture!, serverUrl)} alt={`${art.account}: ${art.card}`} loading="lazy" />
            <strong>{art.card}</strong>
            <span>{art.account}</span>
            <span className={styles.quiet}>{describeAge(art.updatedAt ?? 0, uploads.dataUpdatedAt)} · {formatBytes(art.size ?? 0)}</span>
            <Button size="sm" variant="quiet" icon={<Trash2 size={14} />} aria-label={`Remove ${art.account}\u2019s ${art.card}`} onClick={() => setRemoving(art)}>Remove</Button>
          </li>
        ))}
      </ul>
    </div>
  );
}
