// @vitest-environment happy-dom
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { CareerMachine, CareerMachines, CareerPullResult } from '../../../protocol/generated/views';
import { DEFAULT_SETTINGS, useSettings } from '../../stores/settings';
import { setCatalog } from '../../ui/cosmeticsCatalog';
import * as capsuleData from './capsuleData';
import PullSequence from './PullSequence';
import { CapsuleShopScreen } from './CapsuleShopScreen';

vi.mock('./capsuleSprites', () => ({
  capsuleImage: () => Promise.resolve(null),
  capsuleSprite: () => null,
}));

vi.mock('../careerSound', () => ({
  playCareerCue: vi.fn(),
}));

const ATELIER_MACHINE: CareerMachine = {
  id: 'atelier-press',
  wave: 6,
  archived: false,
  name: 'Atelier Press',
  blurb: 'Fifty framed collector printings across ten series.',
  kind: 'cardstyle',
  cabinet: { body: '#1b2832', trim: '#d6b064' },
  reward: { kind: 'pet', id: 'foil-automaton' },
  title: { kind: 'title', id: 'master-printer' },
  sets: [
    {
      id: 'gilded-relics',
      name: 'Gilded Relics',
      capsule: '#c49a3c',
      reward: { kind: 'sleeve', id: 'set-gilded-relics' },
      items: [
        { id: 'gilded-relics-arcane-signet', card: 'Arcane Signet', rarity: 'uncommon', treatment: 'm15', finish: 'matte' },
        { id: 'gilded-relics-sol-ring', card: 'Sol Ring', rarity: 'rare', treatment: 'm15', finish: 'gilded' },
        { id: 'gilded-relics-mox-opal', card: 'Mox Opal', rarity: 'mythic', treatment: 'popout', finish: 'gilded', layers: { fg: true, fx: true, foilMask: true } },
        { id: 'gilded-relics-mana-vault', card: 'Mana Vault', rarity: 'rare', treatment: 'extended', finish: 'etched' },
        { id: 'gilded-relics-chromatic-lantern', card: 'Chromatic Lantern', rarity: 'common', treatment: 'm15', finish: 'foil' },
      ],
    },
    {
      id: 'retro-burn',
      name: '1997 Storm Press',
      capsule: '#c83e2b',
      reward: { kind: 'sleeve', id: 'set-retro-burn' },
      items: [
        { id: 'retro-burn-lightning-bolt', card: 'Lightning Bolt', rarity: 'rare', treatment: 'retro', finish: 'foil' },
        { id: 'retro-burn-chain-lightning', card: 'Chain Lightning', rarity: 'uncommon', treatment: 'retro', finish: 'matte' },
        { id: 'retro-burn-lava-spike', card: 'Lava Spike', rarity: 'common', treatment: 'retro', finish: 'matte' },
        { id: 'retro-burn-monastery-swiftspear', card: 'Monastery Swiftspear', rarity: 'rare', treatment: 'retro', finish: 'neon' },
        { id: 'retro-burn-goblin-guide', card: 'Goblin Guide', rarity: 'mythic', treatment: 'retro', finish: 'surge' },
      ],
    },
    {
      id: 'elder-dragons',
      name: 'Elder Wyrms',
      capsule: '#a85124',
      reward: { kind: 'sleeve', id: 'set-elder-dragons' },
      items: [
        { id: 'elder-dragons-the-ur-dragon', card: 'The Ur-Dragon', rarity: 'mythic', treatment: 'diorama', finish: 'galaxy', layers: { fg: true, bg: true, frame: true } },
      ],
    },
  ],
};

const LEGACY_MACHINE: CareerMachine = {
  id: 'full-art',
  wave: 1,
  archived: true,
  name: 'Classic Gallery',
  blurb: 'Full-art paintings from Wave 1.',
  kind: 'cardstyle',
  cabinet: { body: '#7a2c28', trim: '#e3b25a' },
  sets: [
    {
      id: 'ukiyo-tides',
      name: 'Ukiyo Tides',
      capsule: '#3a6f8f',
      reward: { kind: 'sleeve', id: 'set-ukiyo-tides' },
      items: [
        { id: 'ukiyo-tides-counterspell', card: 'Counterspell', rarity: 'rare' },
      ],
    },
  ],
};

function renderWithQuery(ui: React.ReactElement) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(<QueryClientProvider client={client}>{ui}</QueryClientProvider>);
}

describe('PullSequence and Atelier Press capsules UI', () => {
  const OriginalResizeObserver = globalThis.ResizeObserver;
  const OriginalIntersectionObserver = globalThis.IntersectionObserver;

  beforeEach(() => {
    // Use reduced motion (still) in unit tests so rip transitions finish synchronously without timers.
    useSettings.setState({ settings: { ...DEFAULT_SETTINGS, animations: false } });
    globalThis.ResizeObserver = class {
      observe() {}
      unobserve() {}
      disconnect() {}
    } as unknown as typeof ResizeObserver;
    globalThis.IntersectionObserver = class {
      observe() {}
      unobserve() {}
      disconnect() {}
    } as unknown as typeof IntersectionObserver;
    setCatalog([
      { kind: 'cardstyle', id: 'gilded-relics-arcane-signet', card: 'Arcane Signet', rarity: 'uncommon', treatment: 'm15', finish: 'matte' },
      { kind: 'cardstyle', id: 'gilded-relics-sol-ring', card: 'Sol Ring', rarity: 'rare', treatment: 'm15', finish: 'gilded' },
      { kind: 'cardstyle', id: 'gilded-relics-mox-opal', card: 'Mox Opal', rarity: 'mythic', treatment: 'popout', finish: 'gilded', layers: { fg: true, fx: true, foilMask: true } },
      { kind: 'cardstyle', id: 'gilded-relics-chromatic-lantern', card: 'Chromatic Lantern', rarity: 'common', treatment: 'm15', finish: 'foil' },
      { kind: 'cardstyle', id: 'retro-burn-lava-spike', card: 'Lava Spike', rarity: 'common', treatment: 'retro', finish: 'matte' },
    ]);
  });

  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
    setCatalog([]);
    useSettings.setState({ settings: DEFAULT_SETTINGS });
    globalThis.ResizeObserver = OriginalResizeObserver;
    globalThis.IntersectionObserver = OriginalIntersectionObserver;
  });

  it('renders FoilBoosterRip for active Wave 6+ cardstyle machines, sorts escalating drama, renders WearButton, and flows into set finale', () => {
    const onDone = vi.fn();
    const onLater = vi.fn();
    const result: CareerPullResult = {
      machine: 'atelier-press',
      tokens: 4,
      left: 7,
      pulls: [
        // Deliberately unsorted: mythic first, then setDone common, then uncommon, then rare
        { item: 'gilded-relics-mox-opal', set: 'gilded-relics', card: 'Mox Opal', setDone: false, machineDone: false },
        { item: 'gilded-relics-chromatic-lantern', set: 'gilded-relics', card: 'Chromatic Lantern', setDone: true, machineDone: false },
        { item: 'gilded-relics-arcane-signet', set: 'gilded-relics', card: 'Arcane Signet', setDone: false, machineDone: false },
        { item: 'gilded-relics-sol-ring', set: 'gilded-relics', card: 'Sol Ring', setDone: false, machineDone: false },
      ],
    };

    renderWithQuery(
      <PullSequence
        result={result}
        machine={ATELIER_MACHINE}
        owned={new Set(['gilded-relics-mana-vault'])}
        onDone={onDone}
        onLater={onLater}
      />,
    );

    // Must render FoilBoosterRip pouch (NOT the legacy gachapon crank)
    const dialog = screen.getByRole('dialog');
    expect(dialog.getAttribute('aria-modal')).toBe('true');
    expect(screen.queryByRole('button', { name: /turn it/i })).toBeNull();
    expect(screen.queryByText(/display case/i)).toBeNull();
    expect(screen.getByText('4 CARDS')).toBeTruthy();
    expect(screen.getByText('Wave 6')).toBeTruthy();
    expect(screen.getByRole('button', { name: /save for later/i })).toBeTruthy();
    // Production mode must not show dev "Reset Pack" button
    expect(screen.queryByRole('button', { name: /reset pack/i })).toBeNull();

    // Sealed pack renders luxury Collector Booster wrapper art and never leaks contained card images into the DOM
    const sealedImgs = [...dialog.querySelectorAll('img')].map((img) => img.getAttribute('src') ?? '');
    expect(sealedImgs.some((src) => src.startsWith('/career-art/booster/atelier-press'))).toBe(true);
    expect(sealedImgs.some((src) => src.includes('/career-art/cardstyle/'))).toBe(false);

    // Rip the sealed foil booster pack
    const tearBtn = screen.getByRole('button', { name: /rip open the atelier press foil booster pack/i });
    fireEvent.click(tearBtn);

    // Order must escalate: Arcane Signet (uncommon) -> Sol Ring (rare) -> Mox Opal (mythic) -> Chromatic Lantern (setDone climax)
    expect(screen.getByRole('heading', { level: 3 }).textContent).toBe('Arcane Signet');
    // WearButton is rendered below the card
    expect(screen.getByRole('button', { name: /wear it/i })).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: /next card/i }));
    expect(screen.getByRole('heading', { level: 3 }).textContent).toBe('Sol Ring');

    fireEvent.click(screen.getByRole('button', { name: /next card/i }));
    expect(screen.getByRole('heading', { level: 3 }).textContent).toBe('Mox Opal');
    // Mox Opal has 3D layers, so Explode 3D toggle is available
    expect(screen.getByRole('button', { name: /explode 3d/i })).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: /next card/i }));
    expect(screen.getByRole('heading', { level: 3 }).textContent).toBe('Chromatic Lantern');
    expect(screen.getByText('Set Complete')).toBeTruthy();

    // Final CTA says Claim Set Reward and transitions into the set finale overlay
    fireEvent.click(screen.getByRole('button', { name: /claim set reward/i }));
    expect(screen.getByText(/gilded relics sleeve is yours/i)).toBeTruthy();
    expect(onDone).not.toHaveBeenCalled();

    // Completing the finale calls onDone
    fireEvent.click(screen.getByRole('button', { name: /done/i }));
    expect(onDone).toHaveBeenCalledTimes(1);
  });

  it('supports single-card pulls cleanly and calls onLater when closed early or dismissed via Escape', () => {
    const onDone = vi.fn();
    const onLater = vi.fn();
    const singlePull: CareerPullResult = {
      machine: 'atelier-press',
      tokens: 2,
      left: 10,
      pulls: [{ item: 'gilded-relics-sol-ring', set: 'gilded-relics', card: 'Sol Ring', setDone: false, machineDone: false }],
    };

    const { unmount } = renderWithQuery(
      <PullSequence
        result={singlePull}
        machine={ATELIER_MACHINE}
        owned={new Set()}
        onDone={onDone}
        onLater={onLater}
      />,
    );

    expect(screen.getByText('1 CARD')).toBeTruthy();
    // Pressing Escape while sealed saves the pull for later
    act(() => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    });
    expect(onLater).toHaveBeenCalledTimes(1);
    unmount();

    // Re-open, rip single card, and collect directly without finale
    renderWithQuery(
      <PullSequence
        result={singlePull}
        machine={ATELIER_MACHINE}
        owned={new Set()}
        onDone={onDone}
        onLater={onLater}
      />,
    );
    fireEvent.click(screen.getByRole('button', { name: /rip open the atelier press foil booster pack/i }));
    expect(screen.getByRole('heading', { level: 3 }).textContent).toBe('Sol Ring');
    fireEvent.click(screen.getByRole('button', { name: /^collect$/i }));
    expect(onDone).toHaveBeenCalledTimes(1);
  });

  it('preserves the classic gachapon crank sequence for archived Legacy machines', () => {
    const onDone = vi.fn();
    const legacyResult: CareerPullResult = {
      machine: 'full-art',
      tokens: 1,
      left: 0,
      pulls: [{ item: 'ukiyo-tides-counterspell', set: 'ukiyo-tides', card: 'Counterspell', setDone: false, machineDone: false }],
    };

    renderWithQuery(
      <PullSequence
        result={legacyResult}
        machine={LEGACY_MACHINE}
        owned={new Set()}
        onDone={onDone}
      />,
    );

    // Classic gachapon crank UI renders instead of FoilBoosterRip
    expect(screen.getByRole('button', { name: /turn it/i })).toBeTruthy();
    expect(screen.queryByRole('button', { name: /rip open/i })).toBeNull();
  });

  it('renders prestige Atelier Press storefront showcase, Pull 1/5/10 buttons, and collapsible Legacy Archive', () => {
    const shopData: CareerMachines = {
      tokens: 12,
      coins: 500,
      tokenPrice: 120,
      bundles: [1, 5, 10],
      machines: [ATELIER_MACHINE, LEGACY_MACHINE],
      owned: [],
      styles: {},
    };
    vi.spyOn(capsuleData, 'useMachines').mockReturnValue({
      data: shopData,
      isPending: false,
      isError: false,
    } as unknown as ReturnType<typeof capsuleData.useMachines>);

    // 1. Storefront renders Atelier Press hero card + collapsed Legacy Archive
    const { unmount } = renderWithQuery(
      <MemoryRouter initialEntries={['/career/capsules']}>
        <Routes>
          <Route path="/career/capsules" element={<CapsuleShopScreen />} />
          <Route path="/career/capsules/:machine" element={<CapsuleShopScreen />} />
        </Routes>
      </MemoryRouter>,
    );
    expect(screen.getByText('Atelier Press')).toBeTruthy();
    expect(screen.getByText(/Wave 6 · Foil Booster Press/i)).toBeTruthy();
    expect(screen.getByText('Legacy Archive')).toBeTruthy();
    // Classic Gallery is inside collapsed archive until opened
    expect(screen.queryByText('Classic Gallery')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: /legacy archive/i }));
    expect(screen.getByText('Classic Gallery')).toBeTruthy();
    unmount();

    // 2. Atelier MachineView renders Pull 1, Pull 5, and Pull 10 when left >= 10
    renderWithQuery(
      <MemoryRouter initialEntries={['/career/capsules/atelier-press']}>
        <Routes>
          <Route path="/career/capsules/:machine" element={<CapsuleShopScreen />} />
        </Routes>
      </MemoryRouter>,
    );
    expect(screen.getByRole('button', { name: /rip 1-card pack/i })).toBeTruthy();
    expect(screen.getByRole('button', { name: /rip 5-card pack/i })).toBeTruthy();
    expect(screen.getByRole('button', { name: /rip 10-card pack/i })).toBeTruthy();
  });
});
