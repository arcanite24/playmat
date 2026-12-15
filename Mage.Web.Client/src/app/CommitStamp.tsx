import { APP_COMMIT, APP_VERSION, commitUrl, displayBaseVersion, extractCommit, shortCommit } from './brand';
import styles from './CommitStamp.module.css';

export interface CommitStampProps {
  /** Optional prefix such as "Playmat" or "Version" shown before the version string. */
  prefix?: string;
  /** Compact layout for subtle footers and menus. */
  compact?: boolean;
  /** Override build version (defaults to APP_VERSION; useful in tests). */
  version?: string;
  /** Override client commit (defaults to APP_COMMIT; useful in tests). */
  commit?: string | null;
  /** Running server commit from serverInfo, shown as fallback or when it differs from the client commit. */
  serverCommit?: string | null;
  /** Running server version from serverInfo, used to extract a commit when serverCommit is absent. */
  serverVersion?: string | null;
}

/** Displays the running app version and a clickable GitHub commit link so players can tell what commit is live (#619). */
export function CommitStamp({
  prefix,
  compact = false,
  version = APP_VERSION,
  commit = APP_COMMIT,
  serverCommit,
  serverVersion,
}: CommitStampProps) {
  const clientHash = extractCommit(commit, version);
  const serverHash = extractCommit(serverCommit, serverVersion);
  const primaryHash = clientHash ?? serverHash;
  const baseVersion = primaryHash ? displayBaseVersion(version) : version;
  const serverDiffers = Boolean(clientHash && serverHash && shortCommit(clientHash) !== shortCommit(serverHash));
  const label = [prefix, baseVersion].filter(Boolean).join(' ');

  return (
    <span className={[styles.stamp, compact ? styles.compact : ''].filter(Boolean).join(' ')}>
      {label && <span>{label}</span>}
      {primaryHash && (
        <>
          {label && <span aria-hidden="true">·</span>}
          <span>
            {!compact && 'commit '}
            <a
              className={styles.commit}
              href={commitUrl(primaryHash)}
              target="_blank"
              rel="noreferrer"
              title={`GitHub commit ${primaryHash}`}
              aria-label={`Running commit ${shortCommit(primaryHash)}`}
            >
              {shortCommit(primaryHash)}
            </a>
          </span>
        </>
      )}
      {serverDiffers && serverHash && (
        <span>
          (server{' '}
          <a
            className={styles.commit}
            href={commitUrl(serverHash)}
            target="_blank"
            rel="noreferrer"
            title={`Server commit ${serverHash}`}
            aria-label={`Server commit ${shortCommit(serverHash)}`}
          >
            {shortCommit(serverHash)}
          </a>
          )
        </span>
      )}
    </span>
  );
}
