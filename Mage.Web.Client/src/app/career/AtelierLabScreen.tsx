import { Eye, Layers, Maximize2, PackageOpen, Palette, RotateCw, Sparkles, Sun } from 'lucide-react';
import { useCallback, useRef, useState, type CSSProperties } from 'react';
import { Link } from 'react-router-dom';
import { registerMessages } from '../i18n';
import careerMessages from '../i18n/en/career';
import { CardFace } from '../ui/CardFace';
import { CardShaderStage } from '../ui/cardTreatments/CardShaderStage';
import { TableLightContext, type TableLight } from '../ui/cardTreatments/TableLightContext';
import { TiltCard } from '../ui/cardTreatments/TiltCard';
import {
  ALL_FINISHES,
  FINISH_LABELS,
  FINISH_NOTES,
  TREATMENT_LABELS,
  isFramedTreatment,
  layerUrlsOf,
  type CardFinish,
  type CardTreatment,
  type ResolvedCardStyle,
} from '../ui/cardTreatments/types';
import { ATELIER_THEMES } from '../ui/cardTreatments/themes';
import type { Rarity } from '../ui/cosmeticsCatalog';
import { FoilBoosterRip, type RipCardItem } from './capsules/FoilBoosterRip';
import { ItemShowcase, type ShowcaseItem } from './capsules/ItemShowcase';
import styles from './AtelierLab.module.css';

registerMessages(careerMessages);

const POC_V = '?v=3';
const WAVE6_V = '?v=5';
const THEME_V = '?v=2';

interface PocCardSpec {
  id: string;
  setLabel?: string;
  card: string;
  manaCost?: string;
  typeText: string;
  power?: string;
  toughness?: string;
  rarity: Rarity;
  treatment: CardTreatment;
  defaultFinish: CardFinish;
  accent: string;
  art: string;
  note: string;
  layers?: {
    fg?: boolean;
    mg?: boolean;
    bg?: boolean;
    vfx?: boolean;
    frame?: boolean;
    fx?: boolean;
    foilMask?: boolean;
    popoutBleed?: number;
  };
}

const BOLT_THEMES: readonly PocCardSpec[] = [
  {
    id: 'atelier-themes-lightning-bolt-comic-panel',
    setLabel: '1. Comic Book',
    card: 'Lightning Bolt',
    manaCost: '{R}',
    typeText: 'Instant',
    rarity: 'mythic',
    treatment: 'borderless',
    defaultFinish: 'halftone',
    accent: '#d94136',
    art: `/career-art/cardstyle/atelier-themes/lightning-bolt-comic-panel.webp${THEME_V}`,
    note: 'Theme 1 (Silver Age Comic Book): Kirby krackle, Mignola India-ink spotting, and Comic Halftone Ben-Day foil.',
    layers: { fx: true, foilMask: true },
  },
  {
    id: 'atelier-themes-lightning-bolt-kaladesh-invention',
    setLabel: '2. Brass Masterpiece',
    card: 'Lightning Bolt',
    manaCost: '{R}',
    typeText: 'Instant',
    rarity: 'mythic',
    treatment: 'm15',
    defaultFinish: 'goldleaf',
    accent: '#c8953c',
    art: `/career-art/cardstyle/atelier-themes/lightning-bolt-kaladesh-invention.webp${THEME_V}`,
    note: 'Theme 2 (Brass Masterpiece): Kaladesh filigree condenser spire, turquoise aether veins, and Kintsugi Gold-Leaf relief.',
    layers: { fx: true, foilMask: true },
  },
  {
    id: 'atelier-themes-lightning-bolt-mystical-archive',
    setLabel: '3. Illuminated Archive',
    card: 'Lightning Bolt',
    manaCost: '{R}',
    typeText: 'Instant',
    rarity: 'mythic',
    treatment: 'borderless',
    defaultFinish: 'goldleaf',
    accent: '#b57d2e',
    art: `/career-art/cardstyle/atelier-themes/lightning-bolt-mystical-archive.webp${THEME_V}`,
    note: 'Theme 3 (Illuminated Archive): Strixhaven Mystical Archive gold-leaf spell circles, calligraphic clouds, and Kintsugi Leaf.',
    layers: { fx: true, foilMask: true },
  },
  {
    id: 'atelier-themes-lightning-bolt-stained-cathedral',
    setLabel: '4. Stained Glass',
    card: 'Lightning Bolt',
    manaCost: '{R}',
    typeText: 'Instant',
    rarity: 'mythic',
    treatment: 'borderless',
    defaultFinish: 'prismatic',
    accent: '#5d4da8',
    art: `/career-art/cardstyle/atelier-themes/lightning-bolt-stained-cathedral.webp${THEME_V}`,
    note: 'Theme 4 (Cathedral Stained Glass): Backlit leaded mosaic glass storm with Enchanted Prism caustics and compass filigree.',
    layers: { fx: true, foilMask: true },
  },
  {
    id: 'atelier-themes-lightning-bolt-neon-cyber',
    setLabel: '5. Neon Ink Ukiyo-e',
    card: 'Lightning Bolt',
    manaCost: '{R}',
    typeText: 'Instant',
    rarity: 'mythic',
    treatment: 'borderless',
    defaultFinish: 'neon',
    accent: '#00c2d1',
    art: `/career-art/cardstyle/atelier-themes/lightning-bolt-neon-cyber.webp${THEME_V}`,
    note: 'Theme 5 (Neon Ink Ukiyo-e): Rain-slick Neo-Kamigawa rooftop and neon valley with Living Ink emissive bloom.',
    layers: { fx: true, foilMask: true },
  },
  {
    id: 'atelier-themes-lightning-bolt-oil-phyrexia',
    setLabel: '6. Obsidian Oil Slick',
    card: 'Lightning Bolt',
    manaCost: '{R}',
    typeText: 'Instant',
    rarity: 'mythic',
    treatment: 'borderless',
    defaultFinish: 'oilslick',
    accent: '#6c3fa8',
    art: `/career-art/cardstyle/atelier-themes/lightning-bolt-oil-phyrexia.webp${THEME_V}`,
    note: 'Theme 6 (Obsidian Oil Slick): Pitch-black biomechanical storm spire with thin-film petrol rainbow interference.',
    layers: { fx: true, foilMask: true },
  },
  {
    id: 'atelier-themes-lightning-bolt-art-deco-gilded',
    setLabel: '7. Gilded Art Deco',
    card: 'Lightning Bolt',
    manaCost: '{R}',
    typeText: 'Instant',
    rarity: 'mythic',
    treatment: 'extended',
    defaultFinish: 'coldfoil',
    accent: '#c9a045',
    art: `/career-art/cardstyle/atelier-themes/lightning-bolt-art-deco-gilded.webp${THEME_V}`,
    note: 'Theme 7 (Gilded Art Deco): 1920s onyx and brass skyscraper sunburst with Cold Foil liquid-chrome mirror metal.',
    layers: { fx: true, foilMask: true },
  },
  {
    id: 'atelier-themes-lightning-bolt-storybook-fable',
    setLabel: '8. Storybook Fable',
    card: 'Lightning Bolt',
    manaCost: '{R}',
    typeText: 'Instant',
    rarity: 'mythic',
    treatment: 'extended',
    defaultFinish: 'confetti',
    accent: '#3f7d58',
    art: `/career-art/cardstyle/atelier-themes/lightning-bolt-storybook-fable.webp${THEME_V}`,
    note: 'Theme 8 (Illuminated Storybook): Arthur Rackham ink-and-watercolor storm crags with parallax Confetti Prism flakes.',
    layers: { fx: true, foilMask: true },
  },
  {
    id: 'atelier-themes-lightning-bolt-silver-noir',
    setLabel: '9. Silver Screen Noir',
    card: 'Lightning Bolt',
    manaCost: '{R}',
    typeText: 'Instant',
    rarity: 'mythic',
    treatment: 'retro',
    defaultFinish: 'ghost',
    accent: '#8c96a6',
    art: `/career-art/cardstyle/atelier-themes/lightning-bolt-silver-noir.webp${THEME_V}`,
    note: 'Theme 9 (Silver Screen Noir): Expressionist monochrome storm with crimson selective color and Ghost Relief shader.',
    layers: { fx: true, foilMask: true },
  },
  {
    id: 'atelier-themes-lightning-bolt-anime-manga',
    setLabel: '10. Hyper-Rare Anime',
    card: 'Lightning Bolt',
    manaCost: '{R}',
    typeText: 'Instant',
    rarity: 'mythic',
    treatment: 'borderless',
    defaultFinish: 'fingerprint',
    accent: '#d64e8c',
    art: `/career-art/cardstyle/atelier-themes/lightning-bolt-anime-manga.webp${THEME_V}`,
    note: 'Theme 10 (Hyper-Rare Anime): Theatrical anime sparkmage key-visual with SIR Engraved topographic contour foil.',
    layers: { fx: true, foilMask: true, frame: true },
  },
];

const WAVE6_PROOFS: readonly PocCardSpec[] = [
  {
    id: 'gilded-relics-mox-opal',
    setLabel: 'HD · Gilded Relics',
    card: 'Mox Opal',
    manaCost: '{0}',
    typeText: 'Legendary Artifact',
    rarity: 'mythic',
    treatment: 'popout',
    defaultFinish: 'gilded',
    accent: '#c49a3c',
    art: `/career-art/cardstyle/gilded-relics/mox-opal.webp${WAVE6_V}`,
    note: 'HD 1120x1564 · NB3 Subagent Test (Gilded Relics): 4-layer 3D Pop-Out with selective 24k gilded foil on the fire opal and interlocking brass gyroscope rings.',
    layers: { fg: true, mg: true, bg: true, vfx: true, frame: true, fx: true, foilMask: true, popoutBleed: 0.08 },
  },
  {
    id: 'shattered-cathedral-sheoldred-the-apocalypse',
    setLabel: 'HD · Shattered Cathedral',
    card: 'Sheoldred, the Apocalypse',
    manaCost: '{2}{B}{B}',
    typeText: 'Legendary Creature - Phyrexian Praetor',
    power: '4',
    toughness: '5',
    rarity: 'mythic',
    treatment: 'borderless',
    defaultFinish: 'etched',
    accent: '#7a508f',
    art: `/career-art/cardstyle/shattered-cathedral/sheoldred-the-apocalypse.webp${WAVE6_V}`,
    note: 'HD 1120x1564 · NB3 Subagent Test (Shattered Cathedral): Borderless crimson-violet stained-glass oil painting with selective Etched Foil across Sheoldred crown, carapace, and glass glints.',
    layers: { fx: true, foilMask: true },
  },
  {
    id: 'retro-control-force-of-will',
    setLabel: 'HD · 1997 Arcane Folio',
    card: 'Force of Will',
    manaCost: '{3}{U}{U}',
    typeText: 'Instant',
    rarity: 'mythic',
    treatment: 'retro',
    defaultFinish: 'surge',
    accent: '#31678f',
    art: `/career-art/cardstyle/retro-control/force-of-will.webp${WAVE6_V}`,
    note: 'HD 1120x1564 · NB3 Subagent Test (1997 Arcane Folio): Classic late-1990s watercolor and oil glaze inside a 1997 Retro blue frame with liquid Surge Foil.',
    layers: { fx: true, foilMask: true },
  },
  {
    id: 'vermilion-wrath-swords-to-plowshares',
    setLabel: 'HD · Vermilion Edict',
    card: 'Swords to Plowshares',
    manaCost: '{W}',
    typeText: 'Instant',
    rarity: 'rare',
    treatment: 'm15',
    defaultFinish: 'gilded',
    accent: '#9c2d3b',
    art: `/career-art/cardstyle/vermilion-wrath/swords-to-plowshares.webp${WAVE6_V}`,
    note: 'HD 1120x1564 · NB3 Subagent Test (Vermilion Edict): Classical sunlit oil painting inside a crisp M15 white frame with Gilded Spot-Foil on the blade, armor trim, and dawn beams.',
    layers: { fx: true, foilMask: true },
  },
  {
    id: 'emerald-titans-birds-of-paradise',
    setLabel: 'HD · Verdant Conservatory',
    card: 'Birds of Paradise',
    manaCost: '{G}',
    typeText: 'Creature - Bird',
    power: '0',
    toughness: '1',
    rarity: 'rare',
    treatment: 'retro',
    defaultFinish: 'foil',
    accent: '#2c7344',
    art: `/career-art/cardstyle/emerald-titans/birds-of-paradise.webp${WAVE6_V}`,
    note: 'HD 1120x1564 · NB3 Subagent Test (Verdant Conservatory): Lush 1990s botanical gouache and oil painting inside a 1997 Retro green frame with Traditional Foil on the five-color plumes.',
    layers: { fx: true, foilMask: true },
  },
  {
    id: 'elder-dragons-niv-mizzet-parun',
    setLabel: 'HD · Elder Wyrms',
    card: 'Niv-Mizzet, Parun',
    manaCost: '{U}{U}{U}{R}{R}{R}',
    typeText: 'Legendary Creature - Dragon Wizard',
    power: '5',
    toughness: '5',
    rarity: 'mythic',
    treatment: 'popout',
    defaultFinish: 'neon',
    accent: '#a85124',
    art: `/career-art/cardstyle/elder-dragons/niv-mizzet-parun.webp${WAVE6_V}`,
    note: 'HD 1120x1564 · NB3 Subagent Test (Elder Wyrms): 4-layer 3D Pop-Out with green-screen keyed Niv-Mizzet fg, copper Izzet spire mg, Ravnica twilight bg, floating lightning vfx, and Living Ink emissive glow.',
    layers: { fg: true, mg: true, bg: true, vfx: true, frame: true, fx: true, foilMask: true, popoutBleed: 0.08 },
  },
  {
    id: 'gilded-relics-sol-ring',
    setLabel: '1. Gilded Relics',
    card: 'Sol Ring',
    manaCost: '{1}',
    typeText: 'Artifact',
    rarity: 'rare',
    treatment: 'm15',
    defaultFinish: 'gilded',
    accent: '#c49a3c',
    art: `/career-art/cardstyle/gilded-relics/sol-ring.webp${WAVE6_V}`,
    note: 'Set 1 (Gilded Relics): Renaissance artificer workbench M15 frame with selective Gilded Spot-Foil on the brass ring, sun core, and gears.',
    layers: { fx: true, foilMask: true },
  },
  {
    id: 'retro-burn-lightning-bolt',
    setLabel: '2. 1997 Storm Press',
    card: 'Lightning Bolt',
    manaCost: '{R}',
    typeText: 'Instant',
    rarity: 'rare',
    treatment: 'retro',
    defaultFinish: 'foil',
    accent: '#c83e2b',
    art: `/career-art/cardstyle/retro-burn/lightning-bolt.webp${WAVE6_V}`,
    note: 'Set 2 (1997 Storm Press): Classic late-1990s acrylic storm painting inside an authentic 1997 Retro red frame with Traditional Foil.',
    layers: { fx: true, foilMask: true },
  },
  {
    id: 'astral-study-rhystic-study',
    setLabel: '3. Astral Observatory',
    card: 'Rhystic Study',
    manaCost: '{2}{U}',
    typeText: 'Enchantment',
    rarity: 'rare',
    treatment: 'extended',
    defaultFinish: 'etched',
    accent: '#294c8a',
    art: `/career-art/cardstyle/astral-study/rhystic-study.webp${WAVE6_V}`,
    note: 'Set 3 (Astral Observatory): Celestial library Extended Art enchantment frame with fine sand-grain Etched Foil across astrolabe and mana runes.',
    layers: { fx: true, foilMask: true },
  },
  {
    id: 'shattered-cathedral-avacyn-angel-of-hope',
    setLabel: '4. Shattered Cathedral',
    card: 'Avacyn, Angel of Hope',
    manaCost: '{5}{W}{W}{W}',
    typeText: 'Legendary Creature - Angel',
    power: '8',
    toughness: '8',
    rarity: 'mythic',
    treatment: 'popout',
    defaultFinish: 'foil',
    accent: '#7a508f',
    art: `/career-art/cardstyle/shattered-cathedral/avacyn-angel-of-hope.webp${WAVE6_V}`,
    note: 'Set 4 (Shattered Cathedral): Character-faithful Avacyn 3D Pop-Out with 4-layer NB3 decomposition (cathedral BG, arches MG, transparent frame, angel FG, light VFX).',
    layers: { fg: true, mg: true, bg: true, vfx: true, frame: true, fx: true, foilMask: true, popoutBleed: 0.08 },
  },
  {
    id: 'shadowbox-realms-cavern-of-souls',
    setLabel: '5. Shadowbox Realms',
    card: 'Cavern of Souls',
    typeText: 'Land',
    rarity: 'mythic',
    treatment: 'diorama',
    defaultFinish: 'galaxy',
    accent: '#246b6e',
    art: `/career-art/cardstyle/shadowbox-realms/cavern-of-souls.webp${WAVE6_V}`,
    note: 'Set 5 (Shadowbox Realms): 4-layer Shadowbox Diorama subterranean crystal grotto with Galaxy Foil shimmer across the spirit river and stalactites.',
    layers: { fg: true, mg: true, bg: true, vfx: true, frame: true, fx: true, foilMask: true, popoutBleed: 0.08 },
  },
  {
    id: 'retro-control-snapcaster-mage',
    setLabel: '6. 1997 Arcane Folio',
    card: 'Snapcaster Mage',
    manaCost: '{1}{U}',
    typeText: 'Creature - Human Wizard',
    power: '2',
    toughness: '1',
    rarity: 'rare',
    treatment: 'retro',
    defaultFinish: 'neon',
    accent: '#31678f',
    art: `/career-art/cardstyle/retro-control/snapcaster-mage.webp${WAVE6_V}`,
    note: 'Set 6 (1997 Arcane Folio): Canonical Snapcaster Mage in a 1997 Retro blue frame with Living Ink emissive bloom along the crackling cerulean rune ribbon.',
    layers: { fx: true, foilMask: true },
  },
  {
    id: 'vermilion-wrath-teferis-protection',
    setLabel: '7. Vermilion Edict',
    card: "Teferi's Protection",
    manaCost: '{2}{W}',
    typeText: 'Instant',
    rarity: 'mythic',
    treatment: 'popout',
    defaultFinish: 'lenticular',
    accent: '#9c2d3b',
    art: `/career-art/cardstyle/vermilion-wrath/teferis-protection.webp${WAVE6_V}`,
    note: 'Set 7 (Vermilion Edict): High-contrast heroic 4-layer 3D Pop-Out with Depth-Relit 2.5D lighting across the golden temporal barrier and citadel.',
    layers: { fg: true, mg: true, bg: true, vfx: true, frame: true, fx: true, foilMask: true, popoutBleed: 0.08 },
  },
  {
    id: 'emerald-titans-heroic-intervention',
    setLabel: '8. Verdant Conservatory',
    card: 'Heroic Intervention',
    manaCost: '{1}{G}',
    typeText: 'Instant',
    rarity: 'rare',
    treatment: 'extended',
    defaultFinish: 'surge',
    accent: '#2c7344',
    art: `/career-art/cardstyle/emerald-titans/heroic-intervention.webp${WAVE6_V}`,
    note: 'Set 8 (Verdant Conservatory): Lush botanical Extended Art featuring Ajani beneath an emerald-gold root shield with Surge Foil ripples.',
    layers: { fx: true, foilMask: true },
  },
  {
    id: 'elder-dragons-the-ur-dragon',
    setLabel: '9. Elder Wyrms',
    card: 'The Ur-Dragon',
    manaCost: '{4}{W}{U}{B}{R}{G}',
    typeText: 'Legendary Creature - Dragon Avatar',
    power: '10',
    toughness: '10',
    rarity: 'mythic',
    treatment: 'diorama',
    defaultFinish: 'galaxy',
    accent: '#a85124',
    art: `/career-art/cardstyle/elder-dragons/the-ur-dragon.webp${WAVE6_V}`,
    note: 'Set 9 (Elder Wyrms): Canonical The Ur-Dragon 4-layer Shadowbox Diorama with cosmic storm backdrop, transparent legendary gold frame, and Galaxy Foil.',
    layers: { fg: true, mg: true, bg: true, vfx: true, frame: true, fx: true, foilMask: true, popoutBleed: 0.08 },
  },
  {
    id: 'dark-grimoire-demonic-tutor',
    setLabel: '10. Obsidian Grimoire',
    card: 'Demonic Tutor',
    manaCost: '{1}{B}',
    typeText: 'Sorcery',
    rarity: 'mythic',
    treatment: 'retro',
    defaultFinish: 'etched',
    accent: '#433159',
    art: `/career-art/cardstyle/dark-grimoire/demonic-tutor.webp${WAVE6_V}`,
    note: 'Set 10 (Obsidian Grimoire): Candlelit gothic painting inside a 1997 Retro black frame with fine metallic Etched Foil on runes, clasps, and candlelight.',
    layers: { fx: true, foilMask: true },
  },
];

const POC_CARDS: readonly PocCardSpec[] = [
  {
    id: 'clockwork-atelier-sol-ring',
    card: 'Sol Ring',
    manaCost: '{1}',
    typeText: 'Artifact',
    rarity: 'rare',
    treatment: 'full-art',
    defaultFinish: 'matte',
    accent: '#a8793a',
    art: '/career-art/cardstyle/clockwork-atelier/sol-ring.webp',
    note: 'Wave 1 Full Art baseline: crisp archival Matte cardstock by default (no forced brass foil).',
  },
  {
    id: 'atelier-poc-sol-ring',
    card: 'Sol Ring',
    manaCost: '{1}',
    typeText: 'Artifact',
    rarity: 'rare',
    treatment: 'm15',
    defaultFinish: 'gilded',
    accent: '#d4a33a',
    art: `/career-art/cardstyle/atelier-poc/sol-ring.webp${POC_V}`,
    note: 'Classic M15 CardConjurer frame with Nano Banana 3 selective foil isolating the brass ring, sun, and gears.',
    layers: { fx: true, foilMask: true },
  },
  {
    id: 'atelier-poc-lightning-bolt',
    card: 'Lightning Bolt',
    manaCost: '{R}',
    typeText: 'Instant',
    rarity: 'rare',
    treatment: 'retro',
    defaultFinish: 'foil',
    accent: '#d2462b',
    art: `/career-art/cardstyle/atelier-poc/lightning-bolt.webp${POC_V}`,
    note: '1997 Retro frame via CardConjurer with Traditional Foil masked to the retro border and bolt, plus Living Ink emissive core.',
    layers: { fx: true, foilMask: true },
  },
  {
    id: 'atelier-poc-rhystic-study',
    card: 'Rhystic Study',
    manaCost: '{2}{U}',
    typeText: 'Enchantment',
    rarity: 'rare',
    treatment: 'extended',
    defaultFinish: 'etched',
    accent: '#3e5aa8',
    art: `/career-art/cardstyle/atelier-poc/rhystic-study.webp${POC_V}`,
    note: 'Extended Art frame via CardConjurer with fine metallic Etched Foil across the brass astrolabe, lanterns, and constellation arcs.',
    layers: { fx: true, foilMask: true },
  },
  {
    id: 'atelier-poc-atraxa-praetors-voice',
    card: "Atraxa, Praetors' Voice",
    manaCost: '{G}{W}{U}{B}',
    typeText: 'Legendary Creature - Phyrexian Angel Horror',
    power: '4',
    toughness: '4',
    rarity: 'mythic',
    treatment: 'popout',
    defaultFinish: 'gilded',
    accent: '#8a52a8',
    art: `/career-art/cardstyle/atelier-poc/atraxa-praetors-voice.webp${POC_V}`,
    note: '3D Pop-Out + Single-Call NB3 4-Layer Decomposition: character-faithful Atraxa with separated stained-glass BG, gothic arches MG, transparent Borderless vector frame, RGBA hero FG, and floating golden god-rays VFX.',
    layers: { fg: true, mg: true, bg: true, vfx: true, frame: true, fx: true, foilMask: true, popoutBleed: 0.08 },
  },
  {
    id: 'atelier-poc-command-tower',
    card: 'Command Tower',
    typeText: 'Land',
    rarity: 'mythic',
    treatment: 'diorama',
    defaultFinish: 'lenticular',
    accent: '#2c5ba8',
    art: `/career-art/cardstyle/atelier-poc/command-tower.webp${POC_V}`,
    note: 'Layered Shadowbox Diorama: Nano Banana 3 inpainted night-sky backdrop, transparent CardConjurer frame, floating spire + 5 mana beams cutout, and 2.5D depth relighting.',
    layers: { fg: true, bg: true, frame: true, fx: true, foilMask: true, popoutBleed: 0.08 },
  },
];

function toResolved(spec: PocCardSpec, finish: CardFinish): ResolvedCardStyle {
  return {
    item: spec.id,
    art: spec.art,
    treatment: spec.treatment,
    finish,
    framed: isFramedTreatment(spec.treatment),
    layers: layerUrlsOf(spec.art, spec.layers),
  };
}

/**
 * Interactive Atelier Treatment Lab (/dev/atelier, /atelier in dev):
 * 1) Live WebGL2 / 3D Diorama Hero Inspector with inline tilt, finish switcher, Explode Layers, and raw map strip.
 * 2) Full 8-Finish comparison matrix on the active card under live table light sliders.
 * 3) Battlefield playmat row showing all 6 frame treatments in Tier-1 CardFace with Tap/Untap and ETB sweep.
 */
export function AtelierLabScreen() {
  const [viewMode, setViewMode] = useState<'bench' | 'ripper'>('bench');
  const [deckMode, setDeckMode] = useState<'themes' | 'wave6' | 'poc'>('themes');
  const activeList = deckMode === 'themes' ? BOLT_THEMES : deckMode === 'wave6' ? WAVE6_PROOFS : POC_CARDS;
  const [selectedId, setSelectedId] = useState<string>(BOLT_THEMES[0].id);
  const [heroFinish, setHeroFinish] = useState<CardFinish>(BOLT_THEMES[0].defaultFinish);
  const [exploded, setExploded] = useState(false);
  const [showMaps, setShowMaps] = useState(false);

  // Curated 5-card showcase booster demonstrating rarity escalation (Matte -> Foil -> Comic -> 4-Layer Pop-Out -> Radial Prism SAR Chase)
  const demoPackCards: readonly RipCardItem[] = [
    {
      id: 'pack-demo-1',
      card: 'Sol Ring',
      setLabel: 'Gilded Relics · Matte Paper Baseline',
      serial: '#001/050',
      rarity: 'common',
      treatment: 'm15',
      finish: 'matte',
      art: `/career-art/cardstyle/gilded-relics/sol-ring.webp${WAVE6_V}`,
      layers: layerUrlsOf(`/career-art/cardstyle/gilded-relics/sol-ring.webp${WAVE6_V}`, { fx: true, foilMask: true }),
    },
    {
      id: 'pack-demo-2',
      card: 'Lightning Bolt',
      setLabel: '1997 Storm Press · Retro Foil',
      serial: '#006/050',
      rarity: 'uncommon',
      treatment: 'retro',
      finish: 'foil',
      art: `/career-art/cardstyle/retro-burn/lightning-bolt.webp${WAVE6_V}`,
      layers: layerUrlsOf(`/career-art/cardstyle/retro-burn/lightning-bolt.webp${WAVE6_V}`, { fx: true, foilMask: true }),
    },
    {
      id: 'pack-demo-3',
      card: 'Lightning Bolt',
      setLabel: 'Theme Showcase · Silver Age Comic Book',
      serial: '#024/050',
      rarity: 'rare',
      treatment: 'borderless',
      finish: 'halftone',
      art: `/career-art/cardstyle/atelier-themes/lightning-bolt-comic-panel.webp${THEME_V}`,
      layers: layerUrlsOf(`/career-art/cardstyle/atelier-themes/lightning-bolt-comic-panel.webp${THEME_V}`, { fx: true, foilMask: true }),
    },
    {
      id: 'pack-demo-4',
      card: 'Avacyn, Angel of Hope',
      setLabel: 'Shattered Cathedral · 4-Layer 3D Pop-Out',
      serial: '#037/050',
      rarity: 'mythic',
      treatment: 'popout',
      finish: 'shattered',
      art: `/career-art/cardstyle/shattered-cathedral/avacyn-angel-of-hope.webp${WAVE6_V}`,
      layers: layerUrlsOf(`/career-art/cardstyle/shattered-cathedral/avacyn-angel-of-hope.webp${WAVE6_V}`, {
        fg: true, mg: true, bg: true, vfx: true, frame: true, fx: true, foilMask: true, popoutBleed: 0.08,
      }),
    },
    {
      id: 'pack-demo-5',
      card: 'The Ur-Dragon',
      setLabel: 'Elder Wyrms · Secret Radial Prism SAR',
      serial: '#050/050',
      rarity: 'mythic',
      treatment: 'diorama',
      finish: 'prismmosaic',
      art: `/career-art/cardstyle/elder-dragons/the-ur-dragon.webp${WAVE6_V}`,
      layers: layerUrlsOf(`/career-art/cardstyle/elder-dragons/the-ur-dragon.webp${WAVE6_V}`, {
        fg: true, mg: true, bg: true, vfx: true, frame: true, fx: true, foilMask: true, popoutBleed: 0.08,
      }),
    },
  ];

  const [tapped, setTapped] = useState(false);
  const [sweepKey, setSweepKey] = useState(0);
  const [quality, setQuality] = useState<TableLight['quality']>('full');
  const [lightX, setLightX] = useState(-0.34);
  const [lightY, setLightY] = useState(-0.44);
  const [globalFinish, setGlobalFinish] = useState<CardFinish | 'default'>('default');
  const [showing, setShowing] = useState<{ item: ShowcaseItem; from: HTMLElement | null } | null>(null);

  const activeSpec = activeList.find((c) => c.id === selectedId) ?? activeList[0];
  const activeResolved = toResolved(activeSpec, heroFinish);
  const hasLayers = Boolean(
    activeResolved.layers.fg || activeResolved.layers.bg || activeResolved.layers.frame || activeResolved.layers.fx || activeResolved.layers.foilMask,
  );

  // Smooth inline pointer tilt for the Hero Bench WebGL2 / 3D card without React re-renders per frame.
  const heroWrapRef = useRef<HTMLDivElement>(null);
  const tiltRef = useRef({ x: 0.18, y: -0.14 });
  const handleHeroMove = useCallback((event: React.PointerEvent<HTMLDivElement>) => {
    const el = heroWrapRef.current;
    if (!el) return;
    const box = el.getBoundingClientRect();
    const x = Math.max(-1, Math.min(1, ((event.clientX - box.left) / box.width) * 2 - 1));
    const y = Math.max(-1, Math.min(1, ((event.clientY - box.top) / box.height) * 2 - 1));
    tiltRef.current = { x, y };
    el.style.setProperty('--mx', x.toFixed(4));
    el.style.setProperty('--my', y.toFixed(4));
    el.style.setProperty('--px', `${(50 + x * 44).toFixed(2)}%`);
    el.style.setProperty('--py', `${(50 + y * 44).toFixed(2)}%`);
    el.style.setProperty('--fx', `${(50 + x * 30).toFixed(2)}%`);
    el.style.setProperty('--fy', `${(50 + y * 30).toFixed(2)}%`);
  }, []);
  const handleHeroLeave = useCallback(() => {
    const el = heroWrapRef.current;
    tiltRef.current = { x: 0, y: 0 };
    if (el) {
      el.style.setProperty('--mx', '0');
      el.style.setProperty('--my', '0');
      el.style.setProperty('--px', '50%');
      el.style.setProperty('--py', '50%');
      el.style.setProperty('--fx', '50%');
      el.style.setProperty('--fy', '50%');
    }
  }, []);

  const selectCard = (spec: PocCardSpec) => {
    setSelectedId(spec.id);
    setHeroFinish(spec.defaultFinish);
    setExploded(false);
  };

  const finishFor = (spec: PocCardSpec): CardFinish => (globalFinish === 'default' ? spec.defaultFinish : globalFinish);

  const openShowcase = (spec: PocCardSpec, finish: CardFinish, from: HTMLElement | null) => {
    const resolved = toResolved(spec, finish);
    setShowing({
      from,
      item: {
        kind: 'cardstyle',
        id: spec.id,
        card: spec.card,
        art: spec.art,
        name: spec.card,
        rarity: spec.rarity,
        treatment: spec.treatment,
        finish,
        layers: resolved.layers,
        source: `${TREATMENT_LABELS[spec.treatment]} · Atelier Lab`,
        note: spec.note,
        accent: spec.accent,
      },
    });
  };

  const rawMapItems = [
    { label: 'Base Card', url: activeResolved.layers.base },
    activeResolved.layers.bg ? { label: 'NB3 Inpainted BG', url: activeResolved.layers.bg } : null,
    activeResolved.layers.mg ? { label: 'NB3 Midground RGBA', url: activeResolved.layers.mg } : null,
    activeResolved.layers.fg ? { label: 'NB3 Hero Cutout RGBA', url: activeResolved.layers.fg } : null,
    activeResolved.layers.vfx ? { label: 'NB3 Floating VFX RGBA', url: activeResolved.layers.vfx } : null,
    activeResolved.layers.frame ? { label: 'Transparent Frame', url: activeResolved.layers.frame } : null,
    activeResolved.layers.foilMask ? { label: 'Foil Mask', url: activeResolved.layers.foilMask } : null,
    activeResolved.layers.fx ? { label: 'Packed FX (R/G/B/A)', url: activeResolved.layers.fx } : null,
  ].filter((x): x is { label: string; url: string } => Boolean(x));

  return (
    <TableLightContext.Provider value={{ x: lightX, y: lightY, quality }}>
      <main className={styles.page}>
        <header className={styles.header}>
          <div>
            <p className={styles.kicker}>Playmat Collectibles Expansion · Live Sandbox</p>
            <h1 className={styles.title}>Atelier Card Treatments Lab</h1>
            <p className={styles.subtitle}>
              Test every frame treatment, WebGL2 surface finish, 3D Pop-Out overhang, Nano Banana 3 layered diorama,
              and battlefield lighting angle live in one place.
            </p>
          </div>
          <div className={styles.headerActions}>
            <button
              type="button"
              className={styles.tapButton}
              aria-pressed={viewMode === 'ripper'}
              onClick={() => setViewMode((m) => (m === 'ripper' ? 'bench' : 'ripper'))}
            >
              <PackageOpen size={15} aria-hidden="true" />
              {viewMode === 'ripper' ? 'Hide Pack Ripper' : 'Test Pack Ripper'}
            </button>
            <Link to="/career/capsules" className={styles.backLink}>Back to Capsules</Link>
          </div>
        </header>

        {viewMode === 'ripper' && (
          <FoilBoosterRip
            title="Atelier Pack Prototype"
            kicker="INTERACTIVE RIP & 3D STACK PROTOTYPE"
            waveLabel="Wave 6"
            packArt="/career-art/booster/atelier-press-cathedral.webp"
            cards={demoPackCards}
          />
        )}

        {/* ---- 1. LIVE INTERACTIVE HERO BENCH (Tier-2 WebGL2 + 3D Diorama + Explode Layers) ---- */}
        <section className={styles.heroBench} aria-label="Interactive WebGL2 Hero Bench">
          <div
            ref={heroWrapRef}
            className={styles.heroStage}
            style={{ '--accent': activeSpec.accent } as CSSProperties}
            onPointerMove={handleHeroMove}
            onPointerLeave={handleHeroLeave}
          >
            <div className={styles.heroTilt} data-exploded={exploded || undefined}>
              <div className={styles.heroCard} data-popout={Boolean(activeResolved.layers.fg || exploded) || undefined}>
                <CardShaderStage
                  key={`${activeSpec.id}-${heroFinish}`}
                  art={activeSpec.art}
                  alt={activeSpec.card}
                  treatment={activeSpec.treatment}
                  finish={heroFinish}
                  layers={activeResolved.layers}
                  tiltRef={tiltRef}
                  exploded={exploded}
                />
              </div>
            </div>
            <span className={styles.heroHint}>Move pointer across card to tilt in 3D</span>
          </div>

          <div className={styles.heroControls}>
            <div className={styles.controlBlock}>
              <span className={styles.controlLabel}>Collection Batch</span>
              <div className={styles.pills}>
                <button
                  type="button"
                  className={styles.pill}
                  aria-pressed={deckMode === 'themes'}
                  onClick={() => {
                    setDeckMode('themes');
                    selectCard(BOLT_THEMES[0]);
                  }}
                >
                  10 Themes on Lightning Bolt
                </button>
                <button
                  type="button"
                  className={styles.pill}
                  aria-pressed={deckMode === 'wave6'}
                  onClick={() => {
                    setDeckMode('wave6');
                    selectCard(WAVE6_PROOFS[0]);
                  }}
                >
                  Wave 6 Atelier Press (10 Set Proofs)
                </button>
                <button
                  type="button"
                  className={styles.pill}
                  aria-pressed={deckMode === 'poc'}
                  onClick={() => {
                    setDeckMode('poc');
                    selectCard(POC_CARDS[4]);
                  }}
                >
                  Original POC Baseline (6)
                </button>
              </div>
            </div>

            <div className={styles.controlBlock}>
              <span className={styles.controlLabel}>
                1. Choose Card ({deckMode === 'themes' ? '10 Themes on Lightning Bolt' : deckMode === 'wave6' ? '1 Proof per Set' : 'POC Treatments'})
              </span>
              <div className={styles.pills}>
                {activeList.map((spec) => (
                  <button
                    key={spec.id}
                    type="button"
                    className={styles.pill}
                    aria-pressed={spec.id === activeSpec.id}
                    onClick={() => selectCard(spec)}
                  >
                    {spec.setLabel ? `${spec.setLabel}: ${spec.card}` : `${spec.card} · ${TREATMENT_LABELS[spec.treatment]}`}
                  </button>
                ))}
              </div>
            </div>

            <div className={styles.controlBlock}>
              <span className={styles.controlLabel}><Sparkles size={14} aria-hidden="true" /> 2. Test Surface Finish (18 WebGL2 Shaders)</span>
              <div className={styles.pills}>
                {ALL_FINISHES.map((finish) => (
                  <button
                    key={finish}
                    type="button"
                    className={styles.pill}
                    aria-pressed={heroFinish === finish}
                    onClick={() => setHeroFinish(finish)}
                  >
                    {FINISH_LABELS[finish]}
                  </button>
                ))}
              </div>
              <p className={styles.finishNote}>
                <strong>{FINISH_LABELS[heroFinish]}:</strong> {FINISH_NOTES[heroFinish]}
              </p>
            </div>

            <p className={styles.heroNote}>{activeSpec.note}</p>

            <div className={styles.actionRow}>
              {hasLayers && (
                <button
                  type="button"
                  className={styles.tapButton}
                  aria-pressed={exploded}
                  onClick={() => setExploded((value) => !value)}
                >
                  <Layers size={15} aria-hidden="true" />
                  {exploded ? 'Collapse 3D Layers' : 'Explode 3D Layers'}
                </button>
              )}
              <button
                type="button"
                className={styles.tapButton}
                onClick={(event) => openShowcase(activeSpec, heroFinish, event.currentTarget)}
              >
                <Maximize2 size={15} aria-hidden="true" />
                Open Full Showcase
              </button>
              <button
                type="button"
                className={styles.tapButton}
                aria-pressed={showMaps}
                onClick={() => setShowMaps((v) => !v)}
              >
                <Eye size={15} aria-hidden="true" />
                {showMaps ? 'Hide Raw Maps' : 'Inspect Raw Maps'}
              </button>
            </div>

            {showMaps && (
              <div className={styles.mapStrip}>
                {rawMapItems.map((m) => (
                  <figure key={m.label} className={styles.mapTile}>
                    <img src={m.url} alt={m.label} draggable={false} />
                    <figcaption>{m.label}</figcaption>
                  </figure>
                ))}
              </div>
            )}
          </div>
        </section>

        {/* ---- 2. ALL 18 FINISHES MATRIX (Tier-1 CardFace side-by-side) ---- */}
        <section className={styles.section} aria-label="All 18 finishes comparison">
          <div className={styles.sectionHead}>
            <div>
              <h2 className={styles.sectionTitle}>All {ALL_FINISHES.length} Finishes on {activeSpec.card} (Board Tier-1)</h2>
              <p className={styles.sectionSub}>Side-by-side comparison of Matte cardstock vs all 17 foil, prism, relief, and comic finishes as rendered on the board. Click any tile to load its full WebGL2 shader above.</p>
            </div>
            <div className={styles.lightBar}>
              <label className={styles.slider}>
                <Sun size={13} aria-hidden="true" /> X
                <input type="range" min={-1} max={1} step={0.05} value={lightX} onChange={(e) => setLightX(Number(e.target.value))} />
              </label>
              <label className={styles.slider}>
                Y
                <input type="range" min={-1} max={1} step={0.05} value={lightY} onChange={(e) => setLightY(Number(e.target.value))} />
              </label>
              <div className={styles.pills}>
                {(['full', 'subtle', 'off'] as const).map((q) => (
                  <button key={q} type="button" className={styles.pill} aria-pressed={quality === q} onClick={() => setQuality(q)}>
                    FX: {q}
                  </button>
                ))}
              </div>
            </div>
          </div>

          <div className={styles.matrixGrid}>
            {ALL_FINISHES.map((finish) => {
              const resolved = toResolved(activeSpec, finish);
              return (
                <button
                  key={`${finish}-${sweepKey}`}
                  type="button"
                  className={[styles.matrixSlot, finish === heroFinish ? styles.matrixActive : ''].join(' ')}
                  onClick={() => setHeroFinish(finish)}
                >
                  <div className={styles.matrixCard}>
                    <CardFace
                      card={{
                        name: activeSpec.card,
                        manaCost: activeSpec.manaCost,
                        typeText: activeSpec.typeText,
                        power: activeSpec.power,
                        toughness: activeSpec.toughness,
                        tapped,
                      }}
                      treatmentOverride={resolved}
                      tapped={tapped}
                      entering={sweepKey > 0}
                    />
                  </div>
                  <span className={styles.matrixLabel} data-finish={finish}>{FINISH_LABELS[finish]}</span>
                </button>
              );
            })}
          </div>
        </section>

        {/* ---- 3. BATTLEFIELD PLAYMAT ROW (All Frame Treatments + Tap / Untap + ETB Sweep) ---- */}
        <section className={styles.section} aria-label="Battlefield playmat preview">
          <div className={styles.sectionHead}>
            <div>
              <h2 className={styles.sectionTitle}>
                {deckMode === 'themes'
                  ? 'All 10 Reusable Themes on Lightning Bolt'
                  : deckMode === 'wave6'
                    ? 'Wave 6 Atelier Press: All 10 Set Proofs'
                    : 'Battlefield Playmat (All Frame Treatments)'}
              </h2>
              <p className={styles.sectionSub}>
                {deckMode === 'themes'
                  ? 'Apples-to-apples gallery of all 10 reusable themes applied to Lightning Bolt with each theme\'s signature WebGL2 finish. Click any card for full-screen 3D inspect.'
                  : deckMode === 'wave6'
                    ? 'One baked proof from each of the 10 Atelier Press sets. Click any card for full-screen WebGL2 / 3D inspect, or select it above to test Explode Layers and finishes.'
                    : 'Tap cards to watch ambient table light shift across masked finishes. Click any card for full-screen WebGL2 inspect.'}
              </p>
            </div>
            <div className={styles.actionRow}>
              <button
                type="button"
                className={styles.tapButton}
                aria-pressed={tapped}
                onClick={() => setTapped((v) => !v)}
              >
                <RotateCw size={15} aria-hidden="true" />
                {tapped ? 'Untap Playmat (0 deg)' : 'Tap All Cards (90 deg)'}
              </button>
              <button
                type="button"
                className={styles.tapButton}
                onClick={() => setSweepKey((k) => k + 1)}
              >
                <Sparkles size={15} aria-hidden="true" />
                Replay ETB Sweep
              </button>
            </div>
          </div>

          <div className={styles.controls}>
            <div className={styles.controlGroup}>
              <span className={styles.controlLabel}>Override Playmat Finish</span>
              <div className={styles.pills}>
                <button
                  type="button"
                  className={styles.pill}
                  aria-pressed={globalFinish === 'default'}
                  onClick={() => setGlobalFinish('default')}
                >
                  Signature Default
                </button>
                {ALL_FINISHES.map((finish) => (
                  <button
                    key={finish}
                    type="button"
                    className={styles.pill}
                    aria-pressed={globalFinish === finish}
                    onClick={() => setGlobalFinish(finish)}
                  >
                    {FINISH_LABELS[finish]}
                  </button>
                ))}
              </div>
            </div>
          </div>

          <div className={styles.playmat}>
            <div className={styles.grid}>
              {activeList.map((spec) => {
                const finish = finishFor(spec);
                const resolved = toResolved(spec, finish);
                return (
                  <article key={`${spec.id}-${sweepKey}`} className={styles.slot}>
                    <TiltCard maxDeg={9} disabled={tapped || (finish === 'matte' && !resolved.layers.fg)}>
                      <button
                        type="button"
                        className={[styles.cardButton, tapped ? styles.tapped : ''].join(' ')}
                        onClick={(event) => openShowcase(spec, finish, event.currentTarget)}
                        aria-label={`Inspect ${spec.card} (${TREATMENT_LABELS[spec.treatment]}, ${FINISH_LABELS[finish]})`}
                      >
                        <CardFace
                          card={{
                            name: spec.card,
                            manaCost: spec.manaCost,
                            typeText: spec.typeText,
                            power: spec.power,
                            toughness: spec.toughness,
                            tapped,
                          }}
                          treatmentOverride={resolved}
                          tapped={tapped}
                          entering={sweepKey > 0}
                        />
                      </button>
                    </TiltCard>
                    <div className={styles.meta}>
                      <div className={styles.badges}>
                        {spec.setLabel && <span className={styles.badge}>{spec.setLabel}</span>}
                        <span className={styles.badge}>{TREATMENT_LABELS[spec.treatment]}</span>
                        <span className={styles.badgeFinish} data-finish={finish}>{FINISH_LABELS[finish]}</span>
                        {spec.layers?.fg && <span className={styles.badgeLayer}><Layers size={11} aria-hidden="true" /> 4-Layer</span>}
                      </div>
                      <h3 className={styles.cardName}>{spec.card}</h3>
                      <p className={styles.cardNote}>{spec.note}</p>
                    </div>
                  </article>
                );
              })}
            </div>
          </div>
        </section>

        {/* ---- 4. REUSABLE 10-THEME STYLES LIBRARY ---- */}
        <section className={styles.section} aria-label="Reusable Atelier Theme Styles">
          <div className={styles.sectionHead}>
            <div>
              <h2 className={styles.sectionTitle}>10 Reusable Signature Themes (art/themes.json)</h2>
              <p className={styles.sectionSub}>
                Permanent visual themes you can apply to any Magic card or capsule set via <code>node art/render-theme.mjs --card "..." --theme &lt;id&gt;</code>. Click a theme to preview its signature WebGL2 finish above.
              </p>
            </div>
          </div>

          <div className={styles.themeGrid}>
            {ATELIER_THEMES.map((theme) => (
              <article
                key={theme.id}
                className={styles.themeCard}
                style={{ '--theme-accent': theme.accent } as CSSProperties}
              >
                <div className={styles.themeTop}>
                  <span className={styles.themeSwatch} aria-hidden="true" />
                  <span className={styles.themeId}>{theme.id}</span>
                  <span className={styles.badge}>{TREATMENT_LABELS[theme.treatment]}</span>
                </div>
                <h3 className={styles.themeName}>{theme.name}</h3>
                <p className={styles.themeInspiration}>
                  <Palette size={12} aria-hidden="true" /> {theme.inspiration}
                </p>
                <p className={styles.themeSummary}>{theme.summary}</p>
                <div className={styles.themeActions}>
                  <button
                    type="button"
                    className={styles.pill}
                    aria-pressed={heroFinish === theme.recommendedFinish}
                    onClick={() => {
                      setHeroFinish(theme.recommendedFinish);
                      window.scrollTo({ top: 0, behavior: 'smooth' });
                    }}
                  >
                    Try {FINISH_LABELS[theme.recommendedFinish]}
                  </button>
                  <button
                    type="button"
                    className={styles.pill}
                    aria-pressed={heroFinish === theme.alternateFinish}
                    onClick={() => {
                      setHeroFinish(theme.alternateFinish);
                      window.scrollTo({ top: 0, behavior: 'smooth' });
                    }}
                  >
                    Alt: {FINISH_LABELS[theme.alternateFinish]}
                  </button>
                </div>
              </article>
            ))}
          </div>
        </section>

        {showing && (
          <ItemShowcase
            key={`${showing.item.id}-${showing.item.finish}`}
            item={showing.item}
            origin={showing.from}
            onClose={() => setShowing(null)}
          />
        )}
      </main>
    </TableLightContext.Provider>
  );
}
