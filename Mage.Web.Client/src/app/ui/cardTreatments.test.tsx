import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fireEvent, render } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { PermanentView } from '../../protocol/generated/views';
import { CardFace } from './CardFace';
import { CardStyleContext, resolveCardStyle } from './cardStyles';
import { setCatalog } from './cosmeticsCatalog';
import { ItemShowcase } from '../career/capsules/ItemShowcase';
import { InteractiveCardStage } from './cardTreatments/InteractiveCardStage';
import { TableLightScope } from './cardTreatments/TableLightScope';
import { ALL_FINISHES, FINISH_LABELS, FINISH_NOTES, finishOf, isFramedTreatment, layerUrlsOf, treatmentOf } from './cardTreatments/types';
import { ATELIER_THEMES } from './cardTreatments/themes';
import { DEFAULT_SETTINGS, useSettings } from '../stores/settings';
import { PermanentStack } from '../match/PermanentStack';
import { CardInspect } from '../decks/CardInspect';

vi.mock('../../core/images/useCardImage', () => ({ useCardImage: () => 'https://cards.scryfall.io/normal/front/a/b/ab.jpg?1' }));

describe('card treatment types and resolution', () => {
  afterEach(() => setCatalog([]));

  it('defaults legacy wave 1-5 card styles to full-art matte with no forced foil', () => {
    setCatalog([
      { kind: 'cardstyle', id: 'ukiyo-tides-counterspell', card: 'Counterspell', rarity: 'rare' },
    ]);
    const resolved = resolveCardStyle('ukiyo-tides-counterspell', 'Counterspell');
    expect(resolved).toBeDefined();
    expect(resolved?.treatment).toBe('full-art');
    expect(resolved?.finish).toBe('matte');
    expect(resolved?.framed).toBe(false);
    expect(resolved?.art).toBe('/career-art/cardstyle/ukiyo-tides/counterspell.webp');
  });

  it('resolves framed, popout, and diorama metadata plus sibling layer URLs', () => {
    setCatalog([
      {
        kind: 'cardstyle',
        id: 'atelier-poc-atraxa-praetors-voice',
        card: "Atraxa, Praetors' Voice",
        rarity: 'mythic',
        treatment: 'popout',
        frameVariant: 'Borderless',
        finish: 'gilded',
        layers: { fg: true, fx: true, foilMask: true, popoutBleed: 0.09 },
      },
    ]);
    const resolved = resolveCardStyle('atelier-poc-atraxa-praetors-voice', "Atraxa, Praetors' Voice");
    expect(resolved?.treatment).toBe('popout');
    expect(resolved?.finish).toBe('gilded');
    expect(resolved?.framed).toBe(true);
    expect(resolved?.layers.fg).toBe('/career-art/cardstyle/atelier-poc/atraxa-praetors-voice.fg.webp');
    expect(resolved?.layers.fx).toBe('/career-art/cardstyle/atelier-poc/atraxa-praetors-voice.fx.webp');
    expect(resolved?.layers.foilMask).toBe('/career-art/cardstyle/atelier-poc/atraxa-praetors-voice.foil-mask.webp');
    expect(resolved?.layers.popoutBleed).toBe(0.09);
  });

  it('falls back safely on unknown treatment or finish strings', () => {
    expect(treatmentOf('unknown')).toBe('full-art');
    expect(finishOf('unknown')).toBe('matte');
    expect(isFramedTreatment('full-art')).toBe(false);
    expect(isFramedTreatment('m15')).toBe(true);
    expect(isFramedTreatment('retro')).toBe(true);
    expect(layerUrlsOf('/a/b.webp').popoutBleed).toBe(0.08);
  });

  it('registers all 19 shader finishes and 10 reusable Atelier themes', () => {
    expect(ALL_FINISHES).toHaveLength(19);
    for (const finish of ALL_FINISHES) {
      expect(finishOf(finish)).toBe(finish);
      expect(FINISH_LABELS[finish].length).toBeGreaterThan(2);
      expect(FINISH_NOTES[finish].length).toBeGreaterThan(10);
    }
    expect(ATELIER_THEMES).toHaveLength(10);
    const ids = new Set(ATELIER_THEMES.map((t) => t.id));
    expect(ids.size).toBe(10);
    for (const theme of ATELIER_THEMES) {
      expect(finishOf(theme.recommendedFinish)).toBe(theme.recommendedFinish);
      expect(finishOf(theme.alternateFinish)).toBe(theme.alternateFinish);
    }
  });
});

describe('CardFace treatment rendering', () => {
  it('hides the full-art HUD overlay for framed CardConjurer treatments and renders Pop-Out overhang', () => {
    const { container } = render(
      <CardFace
        card={{ name: 'Sol Ring', typeText: 'Artifact' }}
        treatmentOverride={{
          item: 'atelier-poc-sol-ring',
          art: '/career-art/cardstyle/atelier-poc/sol-ring.webp',
          treatment: 'popout',
          finish: 'gilded',
          framed: true,
          layers: {
            base: '/career-art/cardstyle/atelier-poc/sol-ring.webp',
            fg: '/career-art/cardstyle/atelier-poc/sol-ring.fg.webp',
            foilMask: '/career-art/cardstyle/atelier-poc/sol-ring.foil-mask.webp',
            popoutBleed: 0.08,
          },
        }}
      />,
    );
    const root = container.firstElementChild as HTMLElement;
    expect(root.dataset.treatment).toBe('popout');
    expect(root.dataset.finish).toBe('gilded');
    // Framed treatments already print the card name in the vector frame, so the HUD overlay stays absent.
    expect(container.querySelector('[class*="styleOverlay"]')).toBeNull();
    // Safe pop-out foreground cutout mounts as a sibling image.
    const imgs = [...container.querySelectorAll('img')].map((img) => img.getAttribute('src'));
    expect(imgs).toContain('/career-art/cardstyle/atelier-poc/sol-ring.webp');
    expect(imgs).toContain('/career-art/cardstyle/atelier-poc/sol-ring.fg.webp');
  });

  it('renders ItemShowcase matte cardstyles without legacy foil layers and supports exploded layers toggle', () => {
    const onClose = vi.fn();
    const { getByRole } = render(
      <ItemShowcase
        item={{
          kind: 'cardstyle',
          id: 'atelier-poc-command-tower',
          card: 'Command Tower',
          art: '/career-art/cardstyle/atelier-poc/command-tower.webp',
          name: 'Command Tower',
          rarity: 'rare',
          treatment: 'diorama',
          finish: 'matte',
          layers: {
            base: '/career-art/cardstyle/atelier-poc/command-tower.webp',
            bg: '/career-art/cardstyle/atelier-poc/command-tower.bg.webp',
            frame: '/career-art/cardstyle/atelier-poc/command-tower.frame.webp',
            fg: '/career-art/cardstyle/atelier-poc/command-tower.fg.webp',
            popoutBleed: 0.08,
          },
        }}
        onClose={onClose}
      />,
    );
    const dialog = getByRole('dialog');
    expect(dialog.getAttribute('data-finish')).toBe('matte');
    expect(dialog.getAttribute('data-kind')).toBe('cardstyle');
    const loupe = getByRole('button', { name: /explode layers/i });
    expect(loupe.getAttribute('aria-pressed')).toBe('false');
    fireEvent.click(loupe);
    expect(loupe.getAttribute('aria-pressed')).toBe('true');
  });

  it('activates living TableLightScope vars and board foil micro-sway in fancy mode, pausing in still mode', () => {
    setCatalog([
      {
        kind: 'cardstyle',
        id: 'gilded-relics-sol-ring',
        card: 'Sol Ring',
        rarity: 'rare',
        treatment: 'm15',
        finish: 'gilded',
        layers: { fx: true, foilMask: true },
      },
    ]);
    const perm = {
      id: 'p1',
      cardId: 'c1',
      name: 'Sol Ring',
      ownerId: 'u1',
      controllerId: 'u1',
      tapped: false,
      cardTypes: ['ARTIFACT'],
    } as unknown as PermanentView;
    const stylesOf = (player: string) => (player === 'u1' ? { 'Sol Ring': 'gilded-relics-sol-ring' } : undefined);

    useSettings.setState({ settings: { ...DEFAULT_SETTINGS, cardStyleFx: 'fancy', animations: true } });
    const { container, rerender } = render(
      <CardStyleContext.Provider value={stylesOf}>
        <TableLightScope>
          <PermanentStack
            group={{ key: 'p1', lead: perm, members: [perm], attachments: [] }}
            width={120}
            sleeve="#2b4560"
            clickable={new Set()}
            selected={new Set()}
            attacking={new Set()}
            blocking={new Set()}
            forward={-1}
            onClick={() => undefined}
          />
        </TableLightScope>
      </CardStyleContext.Provider>,
    );
    expect(container.querySelector('[class*="foilSway"]')).not.toBeNull();
    expect(container.querySelector('[class*="live"]')).not.toBeNull();

    useSettings.setState({ settings: { ...DEFAULT_SETTINGS, cardStyleFx: 'still', animations: true } });
    rerender(
      <CardStyleContext.Provider value={stylesOf}>
        <TableLightScope>
          <PermanentStack
            group={{ key: 'p1', lead: perm, members: [perm], attachments: [] }}
            width={120}
            sleeve="#2b4560"
            clickable={new Set()}
            selected={new Set()}
            attacking={new Set()}
            blocking={new Set()}
            forward={-1}
            onClick={() => undefined}
          />
        </TableLightScope>
      </CardStyleContext.Provider>,
    );
    expect(container.querySelector('[class*="foilSway"]')).toBeNull();
    useSettings.setState({ settings: DEFAULT_SETTINGS });
    setCatalog([]);
  });

  it('renders InteractiveCardStage exploded layers and CardInspect 3D controls for styled cards', () => {
    setCatalog([
      {
        kind: 'cardstyle',
        id: 'gilded-relics-mox-opal',
        card: 'Mox Opal',
        rarity: 'mythic',
        treatment: 'popout',
        finish: 'gilded',
        layers: { fg: true, mg: true, bg: true, vfx: true, frame: true, fx: true, foilMask: true, popoutBleed: 0.08 },
      },
    ]);
    const resolved = resolveCardStyle('gilded-relics-mox-opal', 'Mox Opal')!;
    const { container } = render(
      <InteractiveCardStage cardStyle={resolved} name="Mox Opal" mode="interactive" exploded />,
    );
    expect(container.querySelector('[data-exploded]')).not.toBeNull();
    expect(container.textContent).toContain('Foreground Hero');
    expect(container.textContent).toContain('Floating VFX');

    const stylesOf = () => ({ 'Mox Opal': 'gilded-relics-mox-opal' });
    const { getByRole, queryByRole } = render(
      <CardStyleContext.Provider value={stylesOf}>
        <CardInspect
          card={{ id: 'c2', name: 'Mox Opal', ownerId: 'u1', cardTypes: ['ARTIFACT'] } as unknown as PermanentView}
          onClose={() => undefined}
        />
      </CardStyleContext.Provider>,
    );
    expect(queryByRole('button', { name: /display case/i })).toBeNull();
    const explodeBtn = getByRole('button', { name: /explode 3d/i });
    expect(explodeBtn.getAttribute('aria-pressed')).toBe('false');
    fireEvent.click(explodeBtn);
    expect(explodeBtn.getAttribute('aria-pressed')).toBe('true');

    const printedBtn = getByRole('button', { name: /show printed card/i });
    fireEvent.click(printedBtn);
    expect(printedBtn.getAttribute('aria-pressed')).toBe('true');
    setCatalog([]);
  });

  it('runs zero TableLightScope rAF loops without live foil overlays and stops when the last foil unmounts', () => {
    const rafSpy = vi.spyOn(window, 'requestAnimationFrame').mockImplementation(() => 42);
    const cancelSpy = vi.spyOn(window, 'cancelAnimationFrame').mockImplementation(() => undefined);
    try {
      useSettings.setState({ settings: { ...DEFAULT_SETTINGS, cardStyleFx: 'fancy', animations: true } });

      // Plain board + matte cardstyle must not trigger any TableLightScope rAF loop or ancestor CSS var writes.
      const { container, rerender } = render(
        <TableLightScope>
          <div data-testid="stage-root">
            <CardFace
              card={{ name: 'Counterspell', typeText: 'Instant' }}
              treatmentOverride={{
                item: 'ukiyo-tides-counterspell',
                art: '/career-art/cardstyle/ukiyo-tides/counterspell.webp',
                treatment: 'full-art',
                finish: 'matte',
                framed: false,
                layers: { base: '/career-art/cardstyle/ukiyo-tides/counterspell.webp', popoutBleed: 0.08 },
              }}
            />
          </div>
        </TableLightScope>,
      );
      expect(rafSpy).not.toHaveBeenCalled();
      const stageRoot = container.querySelector('[data-testid="stage-root"]') as HTMLElement;
      expect(stageRoot.style.getPropertyValue('--table-lx')).toBe('');

      // Mounting a foil overlay starts the demand-driven loop and writes vars only to the leaf surface.
      rerender(
        <TableLightScope>
          <div data-testid="stage-root">
            <CardFace
              card={{ name: 'Sol Ring', typeText: 'Artifact' }}
              treatmentOverride={{
                item: 'gilded-relics-sol-ring',
                art: '/career-art/cardstyle/gilded-relics/sol-ring.webp',
                treatment: 'm15',
                finish: 'gilded',
                framed: true,
                layers: { base: '/career-art/cardstyle/gilded-relics/sol-ring.webp', popoutBleed: 0.08 },
              }}
            />
          </div>
        </TableLightScope>,
      );
      expect(rafSpy).toHaveBeenCalledTimes(1);
      const surface = container.querySelector('[data-finish="gilded"][class*="surface"]') as HTMLElement;
      expect(surface.style.getPropertyValue('--table-lx')).not.toBe('');
      expect(stageRoot.style.getPropertyValue('--table-lx')).toBe('');

      // Unmounting the foil overlay cancels the rAF loop immediately.
      rerender(
        <TableLightScope>
          <div data-testid="stage-root" />
        </TableLightScope>,
      );
      expect(cancelSpy).toHaveBeenCalledWith(42);
    } finally {
      rafSpy.mockRestore();
      cancelSpy.mockRestore();
      useSettings.setState({ settings: DEFAULT_SETTINGS });
    }
  });

  it('omits 3D foilStage/foilTilt wrappers on plain unstyled permanents', () => {
    const plainPerm = {
      id: 'p-plain',
      cardId: 'c-plain',
      name: 'Island',
      ownerId: 'u1',
      controllerId: 'u1',
      tapped: false,
      cardTypes: ['LAND'],
    } as unknown as PermanentView;

    useSettings.setState({ settings: { ...DEFAULT_SETTINGS, cardStyleFx: 'fancy', animations: true } });
    const { container } = render(
      <PermanentStack
        group={{ key: 'p-plain', lead: plainPerm, members: [plainPerm], attachments: [] }}
        width={120}
        sleeve="#2b4560"
        clickable={new Set()}
        selected={new Set()}
        attacking={new Set()}
        blocking={new Set()}
        forward={-1}
        onClick={() => undefined}
      />,
    );
    expect(container.querySelector('[class*="foilStage"]')).toBeNull();
    expect(container.querySelector('[class*="foilTilt"]')).toBeNull();
    useSettings.setState({ settings: DEFAULT_SETTINGS });
  });

  it('counter-orients shine and glint sweeps for tapped cards (#654)', () => {
    const permanentCss = readFileSync(resolve(__dirname, '../match/PermanentStack.module.css'), 'utf8');
    expect(permanentCss).toContain('.body.tapped .fxStrike::before');
    expect(permanentCss).toContain('linear-gradient(10deg,');
    expect(permanentCss).toContain('skewY(18deg)');
    expect(permanentCss).toContain('@keyframes kw-glint-tapped');
    expect(permanentCss).toContain('translate: 0 -475%');

    const overlayCss = readFileSync(resolve(__dirname, './cardTreatments/CardTreatmentOverlay.module.css'), 'utf8');
    expect(overlayCss).toContain('rotate(calc(-90deg + var(--ly, 0.32) * -10deg))');
    expect(overlayCss).toContain('.surface[data-tapped].entering::after');
    expect(overlayCss).toContain('linear-gradient(20deg,');
    expect(overlayCss).toContain('@keyframes board-sweep-tapped');
    expect(overlayCss).toContain('translateY(-110%)');
  });
});
