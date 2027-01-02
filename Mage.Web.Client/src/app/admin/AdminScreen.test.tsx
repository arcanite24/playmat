// @vitest-environment happy-dom
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it, vi } from 'vitest';
import { createFakeConnection } from '../../test/fakeConnection';

async function renderAdmin(role: 'owner' | 'moderator', initialEntry = '/admin#feedback') {
  vi.resetModules();
  const connection = createFakeConnection();
  connection.api.staffMe = vi.fn(async () => ({ role, actor: 'neri' }));
  connection.api.adminFeedback = vi.fn(async (status: string | null) => {
    const all = [
      { id: 1, userName: 'alice', type: 'bug', title: '', message: 'Broken card', status: 'new', createdAt: Date.now() },
      { id: 2, userName: 'bob', type: 'idea', title: '', message: 'Nice idea', status: 'seen', createdAt: Date.now() },
    ];
    return status ? all.filter((e) => e.status === status) : all;
  });
  connection.api.adminGetReports = vi.fn(async () => [{ id: 10, reported: 'eve', reason: 'spam', reporter: 'bob', open: true }]);
  connection.api.adminClientErrors = vi.fn(async () => [{ id: 100, message: 'Boom', count: 3, resolved: false }]);
  connection.api.adminServerStats = vi.fn(async () => ({ version: '0.5.0', usersOnline: 4, tables: 1, activeGames: 1 }));
  connection.api.adminUpdateStatus = vi.fn(async () => ({ updateAvailable: false }));

  vi.doMock('../connection', () => connection);
  const { useSession } = await import('../stores/session');
  useSession.setState({ phase: 'signedIn', userName: 'neri', connection: 'open' });
  const { AdminScreen } = await import('./AdminScreen');

  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <MemoryRouter initialEntries={[initialEntry]}>
        <AdminScreen />
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

describe('AdminScreen', () => {
  it('renders grouped sidebar with live inbox badges and honors #feedback hash for owners', async () => {
    await renderAdmin('owner', '/admin#feedback');
    expect(await screen.findByRole('heading', { name: 'Feedback & bugs' })).toBeTruthy();
    expect(screen.getByRole('group', { name: 'Inbox' })).toBeTruthy();
    expect(screen.getByRole('group', { name: 'Live' })).toBeTruthy();
    expect(screen.getByRole('group', { name: 'Server' })).toBeTruthy();
    expect(screen.getByRole('group', { name: 'Platform' })).toBeTruthy();
    expect(screen.getByRole('tab', { name: /Staff/i })).toBeTruthy();
    expect(await screen.findByText('Broken card')).toBeTruthy();
  });

  it('hides admin/owner sections for moderators', async () => {
    await renderAdmin('moderator', '/admin#overview');
    expect(await screen.findByRole('heading', { name: 'Overview' })).toBeTruthy();
    expect(screen.getByRole('group', { name: 'Inbox' })).toBeTruthy();
    expect(screen.getByRole('group', { name: 'Live' })).toBeTruthy();
    expect(screen.queryByRole('group', { name: 'Server' })).toBeNull();
    expect(screen.queryByRole('tab', { name: /Staff/i })).toBeNull();
    expect(screen.getByRole('tab', { name: /Audit log/i })).toBeTruthy();
  });

  it('hides inactive tab panels and pins active panel to column 2 row 1 beside scrollable sidebar', async () => {
    await renderAdmin('owner', '/admin#players');
    expect(await screen.findByRole('heading', { name: 'Online players' })).toBeTruthy();
    const panels = screen.getAllByRole('tabpanel', { hidden: true });
    const active = panels.find((p) => p.getAttribute('data-state') === 'active');
    const inactive = panels.filter((p) => p.getAttribute('data-state') === 'inactive');
    expect(active).toBeTruthy();
    expect(active?.hasAttribute('hidden')).toBe(false);
    expect(inactive.length).toBeGreaterThan(10);
    expect(inactive.every((p) => p.hasAttribute('hidden'))).toBe(true);

    const css = readFileSync(resolve(__dirname, 'AdminScreen.module.css'), 'utf8');
    expect(css).toMatch(/\.sideNav\s*\{[^}]*grid-column:\s*1;[^}]*grid-row:\s*1;[^}]*overflow-y:\s*auto/s);
    expect(css).toMatch(/\.panel\s*\{[^}]*grid-column:\s*2;[^}]*grid-row:\s*1;/s);
    expect(css).toMatch(/\.panel\[hidden\],\s*\.panel\[data-state='inactive'\]\s*\{[^}]*display:\s*none;/s);
  });
});
