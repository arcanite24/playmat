// @vitest-environment happy-dom
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import * as Tooltip from '@radix-ui/react-tooltip';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, render, screen } from '@testing-library/react';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { afterEach, describe, expect, test, vi } from 'vitest';
import { createFakeConnection } from '../test/fakeConnection';

async function load() {
  vi.resetModules();
  const connection = createFakeConnection();
  vi.doMock('./connection', () => connection);
  const { AppShell, MaintenanceChip } = await import('./AppShell');
  const { useServerInfo } = await import('./queries');
  const { useSession } = await import('./stores/session');
  return { AppShell, MaintenanceChip, useServerInfo, useSession, connection };
}

describe('MaintenanceChip and useServerInfo', () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  test('MaintenanceChip switches to maintenance-now as time passes without a refetch', async () => {
    vi.useFakeTimers();
    const start = new Date('2026-11-22T20:00:00Z').getTime();
    vi.setSystemTime(start);

    const { MaintenanceChip, useSession, connection } = await load();
    useSession.setState({ phase: 'signedIn', userName: 'alice', connection: 'open' });
    connection.api.serverInfo = vi.fn(async () => ({
      maintenanceAt: start + 25_000,
      maintenanceMessage: 'Quick restart',
    }));

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={client}>
        <MaintenanceChip />
      </QueryClientProvider>,
    );

    await act(async () => {
      await vi.advanceTimersByTimeAsync(0);
    });
    expect(connection.api.serverInfo).toHaveBeenCalledTimes(1);
    const chip = screen.getByRole('status');
    expect(chip.textContent).toContain('Maintenance at');

    // Advance 30s past maintenanceAt (still before the 60s refetchInterval): the clock tick flips the chip on its own
    await act(async () => {
      await vi.advanceTimersByTimeAsync(30_000);
    });
    expect(connection.api.serverInfo).toHaveBeenCalledTimes(1);
    expect(screen.getByRole('status').textContent).toBe('Maintenance under way');
  });

  test('useServerInfo polls every minute while signed in', async () => {
    vi.useFakeTimers();
    const { useServerInfo, useSession, connection } = await load();
    useSession.setState({ phase: 'signedIn', userName: 'alice', connection: 'open' });
    connection.api.serverInfo = vi.fn(async () => ({ accounts: true }));

    function Probe() {
      useServerInfo();
      return null;
    }

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={client}>
        <Probe />
      </QueryClientProvider>,
    );

    await act(async () => {
      await Promise.resolve();
    });
    expect(connection.api.serverInfo).toHaveBeenCalledTimes(1);

    await act(async () => {
      await vi.advanceTimersByTimeAsync(60_000);
    });
    expect(connection.api.serverInfo).toHaveBeenCalledTimes(2);
  });
});

describe('AppShell staff navbar link', () => {
  test('hides Admin link and skips report queries for non-staff players', async () => {
    const { AppShell, useSession, connection } = await load();
    useSession.setState({ phase: 'signedIn', userName: 'alice', connection: 'open' });
    connection.api.serverInfo = vi.fn(async () => ({ accounts: true, career: false, support: false }));
    connection.api.staffMe = vi.fn(async () => ({ role: null, actor: null }));
    connection.api.adminFeedback = vi.fn(async () => []);
    connection.api.adminGetReports = vi.fn(async () => []);

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={client}>
        <Tooltip.Provider>
          <MemoryRouter initialEntries={['/']}>
            <Routes>
              <Route element={<AppShell />}>
                <Route path="/" element={<div>home</div>} />
              </Route>
            </Routes>
          </MemoryRouter>
        </Tooltip.Provider>
      </QueryClientProvider>,
    );

    await screen.findByText('home');
    await act(async () => {
      await Promise.resolve();
    });
    expect(screen.queryByRole('link', { name: /Admin/i })).toBeNull();
    expect(connection.api.adminFeedback).not.toHaveBeenCalled();
    expect(connection.api.adminGetReports).not.toHaveBeenCalled();
  });

  test('shows Admin link with combined open feedback and reports badge for staff', async () => {
    const { AppShell, useSession, connection } = await load();
    useSession.setState({ phase: 'signedIn', userName: 'neri', connection: 'open' });
    connection.api.serverInfo = vi.fn(async () => ({ accounts: true, career: false, support: false }));
    connection.api.staffMe = vi.fn(async () => ({ role: 'owner', actor: 'neri' }));
    connection.api.adminFeedback = vi.fn(async () => [{ id: 1 }, { id: 2 }, { id: 3 }]);
    connection.api.adminGetReports = vi.fn(async () => [{ id: 10 }, { id: 11 }]);

    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={client}>
        <Tooltip.Provider>
          <MemoryRouter initialEntries={['/']}>
            <Routes>
              <Route element={<AppShell />}>
                <Route path="/" element={<div>home</div>} />
              </Route>
            </Routes>
          </MemoryRouter>
        </Tooltip.Provider>
      </QueryClientProvider>,
    );

    const adminLink = await screen.findByRole('link', { name: /Admin/i });
    expect(adminLink.getAttribute('href')).toBe('/admin#feedback');
    expect(await screen.findByLabelText('5 open reports')).toBeTruthy();
  });

  test('bounds rail grid track and nav overflow while keeping progressive toolbar disclosure in CSS', async () => {
    const css = readFileSync(resolve(__dirname, 'AppShell.module.css'), 'utf8');
    expect(css).toMatch(/\.rail\s*\{[^}]*grid-template-columns:\s*auto minmax\(0,\s*1fr\) auto;/s);
    expect(css).toMatch(/\.nav\s*\{[^}]*min-width:\s*0;/s);
    expect(css).toMatch(/\.secondaryTool\s*\{[^}]*display:\s*none;/s);
    expect(css).toMatch(/\.tertiaryTool\s*\{[^}]*display:\s*none;/s);
  });
});
