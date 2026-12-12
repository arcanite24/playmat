import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen } from '@testing-library/react';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { SwarmScreen } from './SwarmScreen';

function renderAt(path: string) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <MemoryRouter initialEntries={[path]}>
        <Routes>
          <Route path="/swarm" element={<SwarmScreen />} />
          <Route path="/swarm/contributors/:name" element={<SwarmScreen />} />
          <Route path="/swarm/:section" element={<SwarmScreen />} />
        </Routes>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

function mockFetch(routes: Record<string, unknown>) {
  return vi.spyOn(globalThis, 'fetch').mockImplementation(async (input) => {
    const url = typeof input === 'string' ? input : input instanceof URL ? input.toString() : input.url;
    for (const [suffix, body] of Object.entries(routes)) {
      if (url.endsWith(suffix)) {
        return new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } });
      }
    }
    return new Response(JSON.stringify({ error: `unmocked ${url}` }), { status: 404 });
  });
}

afterEach(() => {
  vi.restoreAllMocks();
});

describe('SwarmScreen public tracker', () => {
  it('renders live overview KPIs, active round progress, and accepted feed', async () => {
    mockFetch({
      '/api/v1/status': {
        hosts: 3,
        threads: 28,
        units: { accepted: 19, queued: 5 },
        games_accepted: 1900,
        games_last_hour: 420,
        total_decisions: 69181,
        open_inbox: 0,
        platforms: { 'linux-x86_64': 2, 'macos-aarch64': 1 },
        active_round: {
          id: 3,
          project: 'mana',
          run: 's1-gate',
          round: 1,
          priority: 10,
          trained: false,
          created: 1795600000,
          units: { accepted: 19, queued: 5 },
          games: 1900,
          verify_pending: 1,
        },
      },
      '/api/v1/feed?limit=25': [
        {
          unit: 'mana-r1-u000',
          project: 'mana',
          run: 's1-gate',
          round: 1,
          kind: 'selfplay',
          account: 'brandon',
          host: 'minivac',
          games: 100,
          credit: 145.5,
          done_at: Math.floor(Date.now() / 1000) - 90,
        },
      ],
    });

    renderAt('/swarm');
    expect(await screen.findByText('1,900')).toBeTruthy();
    expect(screen.getByText('69,181')).toBeTruthy();
    expect(screen.getByText(/Active round: mana\/s1-gate round 1/)).toBeTruthy();
    expect(screen.getByText('linux-x86_64: 2')).toBeTruthy();
    expect(screen.getByText('Scaling experiment & next stage')).toBeTruthy();
    expect(screen.getByText('+99 Elo')).toBeTruthy();
    expect(screen.getByText('Moving to Mana@Home + Colab')).toBeTruthy();
    expect(await screen.findByText('mana-r1-u000')).toBeTruthy();
    expect(screen.getByText('brandon')).toBeTruthy();
  });

  it('switches between contributors and teams on the leaderboard', async () => {
    mockFetch({
      '/api/v1/leaderboard?window=all': [
        {
          account: 'alice',
          trust: 'reputable',
          team: 'Azorius Compute',
          accepted_units: 42,
          games: 4200,
          verified_units: 12,
          credit: 520.4,
          credit_pending: 20,
          credit_matured: 500.4,
          credit_frozen: 0,
        },
      ],
      '/api/v1/teams?window=all': [
        {
          id: 1,
          name: 'Azorius Compute',
          description: 'Control players donating CPU',
          created: 1795600000,
          members: 4,
          accepted_units: 120,
          games: 12000,
          credit: 1450.2,
        },
      ],
    });

    renderAt('/swarm/leaderboard');
    expect(await screen.findByText('alice')).toBeTruthy();
    expect(screen.getByText('reputable')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: 'Teams' }));
    expect(await screen.findByText('Azorius Compute')).toBeTruthy();
    expect(screen.getByText('Control players donating CPU')).toBeTruthy();
  });

  it('renders a contributor profile with badges and hosts', async () => {
    mockFetch({
      '/api/v1/contributors/alice': {
        account: 'alice',
        trust: 'trusted',
        team: 'Azorius Compute',
        created: 1795500000,
        accepted_units: 25,
        games: 2500,
        verified_units: 15,
        credit: 310.0,
        credit_pending: 10.0,
        credit_matured: 300.0,
        credit_frozen: 0.0,
        badges: ['First Spark', 'Probation Cleared', '1K Games', 'Verifier', 'Trusted'],
        hosts: [
          { name: 'alice-mac', os: 'macos-aarch64', class: 'strict-1', threads: 8, seen: 1795680000, accepted_units: 25 },
        ],
        recent: [],
      },
    });

    renderAt('/swarm/contributors/alice');
    expect(await screen.findByText('alice-mac')).toBeTruthy();
    expect(screen.getByText('Probation Cleared')).toBeTruthy();
    expect(screen.getByText('Team: Azorius Compute')).toBeTruthy();
  });

  it('renders networks lineage, Archbench Elo chart, and SPRT gates', async () => {
    mockFetch({
      '/api/v1/networks': [
        {
          sha256: '2'.repeat(64),
          label: 'gen-2',
          parent_sha: '1'.repeat(64),
          status: 'promoted',
          created: 1795680000,
          promoted_at: 1795681000,
          download_url: 'https://mana.deimos.studio/api/v1/nets/' + '2'.repeat(64),
          gate_id: 4,
          gate_status: 'promoted',
          gate_elo: 42.5,
          gate_llr: 3.12,
          bench_elo: 1125.0,
          bench_ci95: 38.0,
          bench_games: 200,
          anchors: [{ opponent: 'host@s6', wins: 132, draws: 4, losses: 64, elo: 1125.0, ci95: 38.0 }],
        },
        {
          sha256: '1'.repeat(64),
          label: 'gen-1',
          parent_sha: null,
          status: 'superseded',
          created: 1795600000,
          promoted_at: 1795600000,
          download_url: 'https://mana.deimos.studio/api/v1/nets/' + '1'.repeat(64),
          gate_id: null,
          gate_status: null,
          gate_elo: null,
          gate_llr: null,
          bench_elo: 1030.0,
          bench_ci95: 40.0,
          bench_games: 200,
          anchors: [],
        },
      ],
      '/api/v1/gates': [
        {
          id: 4,
          round_id: 10,
          project: 'main',
          run: 's4',
          round: 2,
          candidate_sha: '2'.repeat(64),
          candidate_label: 'gen-2',
          baseline_sha: '1'.repeat(64),
          baseline_label: 'gen-1',
          status: 'promoted',
          held: false,
          auto_promote: true,
          elo0: 0,
          elo1: 10,
          alpha: 0.05,
          beta: 0.05,
          lower_bound: -2.944,
          upper_bound: 2.944,
          wins: 140,
          draws: 10,
          losses: 90,
          elo: 42.5,
          elo_ci95: 35.0,
          llr: 3.12,
          max_share: 0.5,
          top_account_share: 0.35,
          created: 1795680000,
          decided_at: 1795681000,
          decision_reason: 'SPRT passed',
        },
      ],
    });

    renderAt('/swarm/networks');
    expect(await screen.findByText(/Gate #4: gen-2 vs gen-1/)).toBeTruthy();
    expect(screen.getByRole('img', { name: /Archbench Elo over network generations/ })).toBeTruthy();
    expect(screen.getByText(/1125 \+\/- 38 \(200g\)/)).toBeTruthy();
    expect(screen.getByText(/host@s6: 132-4-64/)).toBeTruthy();
  });

  it('registers a volunteer worker token on /swarm/contribute and fills commands', async () => {
    mockFetch({
      '/api/v1/register': { id: 42, token: 'mana_worker_minted_demo' },
    });

    renderAt('/swarm/contribute');
    fireEvent.change(screen.getByLabelText(/Contributor handle/), { target: { value: 'new_volunteer' } });
    fireEvent.click(screen.getByRole('button', { name: 'Create worker token' }));

    expect(await screen.findByText(/Token created for/)).toBeTruthy();
    expect(screen.getAllByText(/MANA_TOKEN=mana_worker_minted_demo/).length).toBeGreaterThanOrEqual(1);
  });

  it('lists live swarm games on /swarm/watch and steps through a game answer log', async () => {
    mockFetch({
      '/api/v1/watch?limit=24': [
        {
          unit: 's6-u000',
          project: 'main',
          run: 's6',
          round: 1,
          kind: 'match',
          deal: 900,
          account: 'alice',
          host: 'alice-pc',
          learner_seat: 0,
          opponent: 'host@s6',
          winner: 0,
          turns: 8,
          answers: 3,
          recorded: 0,
          log_sha256: 'a'.repeat(64),
          done_at: 1795680000,
        },
      ],
      '/api/v1/watch/s6-u000/900': {
        game: {
          unit: 's6-u000',
          project: 'main',
          run: 's6',
          round: 1,
          kind: 'match',
          deal: 900,
          account: 'alice',
          host: 'alice-pc',
          learner_seat: 0,
          opponent: 'host@s6',
          winner: 0,
          turns: 8,
          answers: 3,
          recorded: 0,
          log_sha256: 'a'.repeat(64),
          done_at: 1795680000,
        },
        tokens: ['0m1', '1m1', '0A0'],
        note: '',
      },
    });

    renderAt('/swarm/watch');
    expect(await screen.findByText(/s6-u000 #900/)).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: /Inspect deal 900/ }));
    expect(await screen.findByText(/P0 mulligan \(keep\)/)).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Next' }));
    expect(await screen.findByText(/P1 mulligan \(keep\)/)).toBeTruthy();
  });

  it('renders plain-English landing page sections, top contributors, and strength progress on /swarm', async () => {
    mockFetch({
      '/api/v1/status': {
        hosts: 4,
        threads: 22,
        units: { accepted: 20, queued: 2 },
        games_accepted: 2500,
        games_last_hour: 300,
        total_decisions: 85000,
        open_inbox: 0,
        platforms: { 'linux-x86_64': 2, 'macos-aarch64': 1, 'windows-x86_64': 1 },
        active_round: null,
      },
      '/api/v1/feed?limit=25': [],
      '/api/v1/leaderboard?window=all': [
        {
          account: 'homelab',
          trust: 'trusted',
          team: null,
          accepted_units: 20,
          games: 2500,
          verified_units: 10,
          credit: 420.5,
          credit_pending: 0,
          credit_matured: 420.5,
          credit_frozen: 0,
        },
      ],
      '/api/v1/networks': [
        {
          sha256: '3'.repeat(64),
          label: 'mana-zero-g1',
          parent_sha: null,
          status: 'promoted',
          created: 1795812716,
          promoted_at: 1795813000,
          download_url: 'https://mana.deimos.studio/api/v1/nets/' + '3'.repeat(64),
          gate_id: 1,
          gate_status: 'promoted',
          gate_elo: 180.0,
          gate_llr: 3.1,
          bench_elo: 980.0,
          bench_ci95: 65.0,
          bench_games: 40,
          anchors: [],
        },
      ],
    });

    renderAt('/swarm');
    expect(await screen.findByRole('heading', { name: /Help train Playmat's Magic AI/ })).toBeTruthy();
    expect(screen.getByRole('link', { name: /Start contributing/ })).toBeTruthy();
    expect(screen.getByText('How it works')).toBeTruthy();
    expect(screen.getByText('Pick how you want to help')).toBeTruthy();
    expect(await screen.findByText('homelab')).toBeTruthy();
    expect((await screen.findAllByText('mana-zero-g1')).length).toBeGreaterThanOrEqual(1);
  });

  it('thins x-axis labels, splits 0-win -600 floor, and supports lineage filtering on dense Elo charts', async () => {
    const denseNetworks = Array.from({ length: 40 }, (_, i) => {
      const isTx = i >= 34;
      const label = isTx ? `mana-zero-tx-v2-g${i - 34}` : `mana-zero-g${i}`;
      const isFloor = i < 10 && i % 2 === 0;
      return {
        sha256: i.toString(16).padStart(64, '0'),
        label,
        parent_sha: null,
        status: i === 39 ? 'promoted' : 'candidate',
        created: 1795800000 + i * 1000,
        promoted_at: i === 39 ? 1795850000 : null,
        download_url: `https://mana.deimos.studio/api/v1/nets/${i}`,
        gate_id: null,
        gate_status: null,
        gate_elo: null,
        gate_llr: null,
        bench_elo: isFloor ? -600.0 : 500 + i * 15,
        bench_ci95: isFloor ? 0.0 : 90.0,
        bench_games: 40,
        anchors: [],
      };
    });

    mockFetch({
      '/api/v1/networks': denseNetworks,
      '/api/v1/gates': [],
    });

    renderAt('/swarm/networks');
    const svg = await screen.findByRole('img', { name: /Archbench Elo over network generations/ });
    // Thinned x-axis labels: must not render all 40 generation labels on top of each other
    const xLabels = Array.from(svg.querySelectorAll('text')).filter((el) =>
      /^(mz-|txv2-)/.test(el.textContent ?? ''),
    );
    expect(xLabels.length).toBeGreaterThanOrEqual(2);
    expect(xLabels.length).toBeLessThanOrEqual(8);

    // Anchor line and split floor lane appear for dense data containing -600 0-win points
    expect(screen.getByText('host@s6 = 1000')).toBeTruthy();
    expect(screen.getByText('0-win floor')).toBeTruthy();

    // Switching to Linear scale collapses the split floor lane
    fireEvent.click(screen.getByRole('button', { name: 'Linear scale' }));
    expect(screen.queryByText('0-win floor')).toBeNull();

    // Lineage filter narrows points to the chosen series (6 tx-v2 nets + 1 active ring = 7 circles)
    fireEvent.click(screen.getByRole('button', { name: /mana-zero-tx-v2/ }));
    expect(screen.getAllByText('mana-zero-tx-v2-g5').length).toBeGreaterThanOrEqual(1);
    expect(svg.querySelectorAll('circle').length).toBe(7);
  });
});

describe('Training telemetry', () => {
  it('separates live gate results, stale training data and the frozen comparison', async () => {
    const model = { policy: 0.522, value: 0.368, accuracy: 0.8 };
    mockFetch({
      '/mana-training.json': {
        version: 1, gen: 65, champion: 61, gate: 77, phase: 'wait_eval', updated: 1,
        history: [64, 65].map(round => ({ ...model, round, members: [], parent: 'r' + (round - 1) })),
        worker: { outcomes: 20, releases: 3, failures: 0, jobs: 4, rate: 140 },
        comparison: { models: { balanced: model }, held: 32425, matches: [], phase: 'screen' },
      },
      '/api/v1/gates': [
        { id: 77, round_id: 264, project: 'phase8-gate', run: 'txv3', status: 'running',
          wins: 47, losses: 66, draws: 7, elo: -55.47 },
      ],
      '/api/v1/status': { active_round: { id: 264, round: 65, run: 'txv3', project: 'phase8-gate',
        games: 120, units: { accepted: 6, queued: 14 }, created: 100 } },
    });
    renderAt('/swarm/training');
    expect(await screen.findByText(/Stale report/)).toBeTruthy();
    expect(await screen.findByText(/47 wins/)).toBeTruthy();
    expect((await screen.findByRole('progressbar')).getAttribute('aria-valuenow')).toBe('30');
    expect(screen.queryByText(/average pace/)).toBeNull();
    expect(screen.getByText('balanced')).toBeTruthy();
    expect(screen.getByText(/Queued after/)).toBeTruthy();
    expect(screen.getByRole('link', { name: 'Training' }).getAttribute('aria-current')).toBe('page');
  });
});
