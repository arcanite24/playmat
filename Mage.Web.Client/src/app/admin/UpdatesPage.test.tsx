import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { createApi } from '../../protocol/generated/api';
import type { UpdateStatus } from '../../protocol/generated/views';
import { UpdatesPage } from './UpdatesPage';
import { updateTag } from './updateTag';

describe('UpdatesPage (#604)', () => {
  it('maps master display versions (vX.Y.Z+<sha>) to pullable sha-<sha> Docker tags', () => {
    expect(updateTag({ channel: 'master', latestVersion: 'v0.4.0+1cc9a92', latestCommit: '1cc9a92deadbeef' })).toBe('sha-1cc9a92');
    expect(updateTag({ channel: 'release', latestVersion: 'v0.4.0' })).toBe('v0.4.0');
    expect(updateTag({ channel: 'master', latestVersion: 'sha-abcdef1' })).toBe('sha-abcdef1');
    expect(updateTag({ channel: 'master', latestCommit: '1cc9a92deadbeef' })).toBe('sha-1cc9a92');
  });

  it('displays the latestVersion label on the Update button while sending the sha-<sha> tag', async () => {
    const status: UpdateStatus = {
      enabled: true,
      published: true,
      channel: 'master',
      currentVersion: 'sha-0000001',
      latestVersion: 'v0.4.0+1cc9a92',
      latestCommit: '1cc9a92deadbeef',
      updateAvailable: true,
      updater: { running: true, ready: true, busy: false },
    };
    const call = vi.fn(async (method: string) => {
      if (method === 'adminUpdateStatus') return status;
      if (method === 'adminUpdateApply') return { ...status, updater: { ...status.updater, busy: true } };
      return null;
    });
    const api = createApi({ call: call as unknown as Parameters<typeof createApi>[0]['call'] });
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={client}>
        <UpdatesPage api={api} role="owner" />
      </QueryClientProvider>,
    );

    const button = await screen.findByRole('button', { name: /Update to v0\.4\.0\+1cc9a92/i });
    fireEvent.click(button);
    const confirm = await screen.findByRole('button', { name: 'Update now' });
    fireEvent.click(confirm);

    await waitFor(() => {
      expect(call).toHaveBeenCalledWith('adminUpdateApply', 'sha-1cc9a92');
    });
  });
});
