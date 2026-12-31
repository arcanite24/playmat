// @vitest-environment happy-dom
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { createApi } from '../../protocol/generated/api';
import type { FeedbackEntry } from '../../protocol/generated/views';
import { FeedbackPage } from './FeedbackPage';

const SAMPLE: FeedbackEntry[] = [
  {
    id: 16,
    userName: 'Davids9N',
    type: 'bug',
    title: '',
    message: "Commander's Plate forces 5 mana to equip commander.",
    context: '/ · v0.5.0+b9356d1',
    status: 'new',
    createdAt: Date.now() - 60_000,
  },
  {
    id: 15,
    userName: 'Davids9N',
    type: 'idea',
    title: '',
    message: 'Add a slider to increase the size of the stack.',
    context: '/history · v0.5.0+d7dc6fd',
    status: 'new',
    createdAt: Date.now() - 120_000,
  },
  {
    id: 9,
    userName: 'rndm_rob',
    type: 'bug',
    title: 'Anikthea token issue',
    message: 'Anikthea exiles enchantment without Zombie copy.',
    context: '/guide · v0.5.0+cf0d978',
    status: 'seen',
    note: 'Checking game log',
    handledBy: 'neri',
    createdAt: Date.now() - 300_000,
  },
];

function setup(entries = SAMPLE) {
  const adminFeedback = vi.fn().mockResolvedValue(entries);
  const adminFeedbackMark = vi.fn().mockResolvedValue({});
  const call = vi.fn((method: string, ...args: unknown[]) => {
    if (method === 'adminFeedback') return adminFeedback(...args);
    if (method === 'adminFeedbackMark') return adminFeedbackMark(...args);
    return Promise.resolve([]);
  });
  const api = createApi({ call });
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <FeedbackPage api={api} />
    </QueryClientProvider>,
  );
  return { adminFeedback, adminFeedbackMark };
}

describe('FeedbackPage', () => {
  it('renders new reports with empty title and parsed context chips', async () => {
    setup();
    expect(await screen.findByText("Commander's Plate forces 5 mana to equip commander.")).toBeTruthy();
    expect(screen.getByText('v0.5.0+b9356d1')).toBeTruthy();
    expect(screen.getByText('/history')).toBeTruthy();
    expect(screen.queryByText('Anikthea token issue')).toBeNull();
  });

  it('filters by status, type, and search query', async () => {
    setup();
    await screen.findByText("Commander's Plate forces 5 mana to equip commander.");

    fireEvent.click(screen.getByRole('button', { name: /Bug\s*1/i }));
    expect(screen.getByText("Commander's Plate forces 5 mana to equip commander.")).toBeTruthy();
    expect(screen.queryByText('Add a slider to increase the size of the stack.')).toBeNull();

    fireEvent.click(screen.getByRole('button', { name: /Seen\s*1/i }));
    expect(await screen.findByText('Anikthea token issue')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: /All\s*3/i }));
    fireEvent.click(screen.getByRole('button', { name: /All types/i }));
    fireEvent.change(screen.getByLabelText('Search reports'), { target: { value: 'slider' } });
    expect(screen.getByText('Add a slider to increase the size of the stack.')).toBeTruthy();
    expect(screen.queryByText("Commander's Plate forces 5 mana to equip commander.")).toBeNull();
  });

  it('marks a bug report done with a staff note', async () => {
    const { adminFeedbackMark } = setup([SAMPLE[0]]);
    await screen.findByText("Commander's Plate forces 5 mana to equip commander.");
    fireEvent.change(screen.getByLabelText('Note'), { target: { value: 'Fixed CommanderPredicate' } });
    fireEvent.click(screen.getByRole('button', { name: 'Mark done' }));
    await waitFor(() => {
      expect(adminFeedbackMark).toHaveBeenCalledWith(16, 'done', 'Fixed CommanderPredicate');
    });
  });
});
