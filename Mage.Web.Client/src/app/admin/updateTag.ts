import type { UpdateStatus } from '../../protocol/generated/views';

/** Pullable Docker tag for an update target: master display versions (vX.Y.Z+<sha>) map to sha-<sha>. */
export function updateTag(status: Pick<UpdateStatus, 'latestVersion' | 'latestCommit' | 'channel'>): string | undefined {
  const version = status.latestVersion?.trim();
  if (!version) {
    return status.channel !== 'release' && status.latestCommit ? `sha-${status.latestCommit.slice(0, 7)}` : undefined;
  }
  const match = /^v[0-9]+\.[0-9]+\.[0-9]+(?:-[A-Za-z0-9.]+)?\+([0-9a-f]{7,40})$/i.exec(version);
  return match ? `sha-${match[1].toLowerCase()}` : version;
}
