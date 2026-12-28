import type { CardStyleLayers } from '../../../protocol/generated/views';

export type CardTreatment =
  | 'full-art'
  | 'm15'
  | 'extended'
  | 'borderless'
  | 'retro'
  | 'showcase'
  | 'popout'
  | 'diorama';

export type CardFinish =
  | 'matte'
  | 'foil'
  | 'etched'
  | 'gilded'
  | 'surge'
  | 'galaxy'
  | 'neon'
  | 'lenticular'
  | 'shattered'
  | 'starlight'
  | 'fingerprint'
  | 'oilslick'
  | 'coldfoil'
  | 'confetti'
  | 'goldleaf'
  | 'prismatic'
  | 'ghost'
  | 'halftone'
  | 'prismmosaic';

export const ALL_TREATMENTS: readonly CardTreatment[] = [
  'full-art',
  'm15',
  'extended',
  'borderless',
  'retro',
  'showcase',
  'popout',
  'diorama',
];

export const ALL_FINISHES: readonly CardFinish[] = [
  'matte',
  'foil',
  'etched',
  'gilded',
  'surge',
  'galaxy',
  'neon',
  'lenticular',
  'shattered',
  'starlight',
  'fingerprint',
  'oilslick',
  'coldfoil',
  'confetti',
  'goldleaf',
  'prismatic',
  'ghost',
  'halftone',
  'prismmosaic',
];

export const TREATMENT_LABELS: Record<CardTreatment, string> = {
  'full-art': 'Full Art',
  m15: 'M15 Framed',
  extended: 'Extended Art',
  borderless: 'Borderless',
  retro: 'Retro Frame',
  showcase: 'Showcase',
  popout: '3D Pop-Out',
  diorama: 'Layered Diorama',
};

export const FINISH_LABELS: Record<CardFinish, string> = {
  matte: 'Matte',
  foil: 'Traditional Foil',
  etched: 'Etched Foil',
  gilded: 'Gilded Spot-Foil',
  surge: 'Surge Foil',
  galaxy: 'Galaxy Foil',
  neon: 'Living Ink',
  lenticular: 'Depth-Relit 2.5D',
  shattered: 'Shattered Ice',
  starlight: 'Starlight Cross',
  fingerprint: 'SIR Engraved',
  oilslick: 'Oil Slick',
  coldfoil: 'Cold Foil',
  confetti: 'Confetti Prism',
  goldleaf: 'Kintsugi Leaf',
  prismatic: 'Enchanted Prism',
  ghost: 'Ghost Relief',
  halftone: 'Comic Halftone',
  prismmosaic: 'Radial Prism SAR',
};

export const FINISH_NOTES: Record<CardFinish, string> = {
  matte: 'Archival uncoated cotton cardstock with calm directional table light.',
  foil: 'Aluminized silver substrate beneath translucent ink with pearlescent sheen.',
  etched: 'Ultra-fine metallic sand-grain luster restricted to non-black masked areas.',
  gilded: 'Velvety matte stock paired with raised embossed 24k antique gold spot-foil.',
  surge: 'Liquid-platinum S-curve specular waves sculpted across the 3D depth map.',
  galaxy: '3-depth parallax starfield with 4-point cross flares and sweeping nebula holo.',
  neon: 'Moody shadow contrast with 5-tap self-illuminating emissive shader bloom.',
  lenticular: 'Sculptural 3-point museum relighting with strong 2.5D depth parallax and rim light.',
  shattered: 'Voronoi cracked-ice crystal shards with randomized per-facet specular normals.',
  starlight: 'Yu-Gi-Oh! Starlight inspired dual-axis micro-etched grid with perpendicular diffraction rays.',
  fingerprint: 'Pokemon SIR inspired topographic contour grooves sculpted directly along depth-map contours.',
  oilslick: 'Phyrexia Oil Slick obsidian matte shadows with thin-film petrol rainbow interference on reliefs.',
  coldfoil: 'Flesh & Blood Cold Foil razor-sharp brushed liquid-chrome mirror metal strictly on masked accents.',
  confetti: 'Suspended depth-parallax hexagonal prism flakes flashing cleanly into view as you tilt.',
  goldleaf: 'Hand-beaten crinkled antique gold leaf with Kintsugi gilded veins traced along depth edges.',
  prismatic: 'Lorcana Enchanted inspired stained-glass caustics and grazing-angle geometric compass filigree.',
  ghost: 'Yu-Gi-Oh! Ghost Rare alabaster relief sculpture revealing spectral phantom hues when tilted.',
  halftone: 'Angled comic-book Ben-Day halftone screen with bold ink contours and chrome flash highlights.',
  prismmosaic: 'Concentric radial diffraction rings with sparkling square pixel-prism mosaic tiles and embossed center sheen.',
};

export interface ResolvedLayerUrls {
  base: string;
  fg?: string;
  mg?: string;
  bg?: string;
  vfx?: string;
  frame?: string;
  fx?: string;
  foilMask?: string;
  popoutBleed: number;
}

export interface ResolvedCardStyle {
  item: string;
  art: string;
  treatment: CardTreatment;
  finish: CardFinish;
  frameVariant?: string;
  /** True when the card art already bakes an authentic frame + rules typography (so CardFace hides .styleOverlay). */
  framed: boolean;
  /** True for a player's own uploaded picture (stores/cardArt.ts): drawn flat, always with the card's real text at hand. */
  custom?: boolean;
  layers: ResolvedLayerUrls;
}

const TREATMENT_SET = new Set<string>(ALL_TREATMENTS);
const FINISH_SET = new Set<string>(ALL_FINISHES);

export function treatmentOf(value: string | undefined | null): CardTreatment {
  return value && TREATMENT_SET.has(value) ? (value as CardTreatment) : 'full-art';
}

export function finishOf(value: string | undefined | null): CardFinish {
  return value && FINISH_SET.has(value) ? (value as CardFinish) : 'matte';
}

/** Framed treatments bake crisp CardConjurer typography onto the card, replacing the slim full-art HUD plate. */
export function isFramedTreatment(treatment: CardTreatment): boolean {
  return treatment !== 'full-art';
}

/** Sibling layer URLs derived from a card style's base "<dir>/<slug>.webp" path and its manifest flags. */
export function layerUrlsOf(
  baseUrl: string,
  layers?: (CardStyleLayers & { mg?: boolean; vfx?: boolean }) | null,
): ResolvedLayerUrls {
  const [pathOnly, query] = baseUrl.split('?');
  const suffix = query ? `?${query}` : '';
  const stem = pathOnly.endsWith('.webp') ? pathOnly.slice(0, -5) : pathOnly.replace(/\.[^/.]+$/, '');
  return {
    base: baseUrl,
    fg: layers?.fg ? `${stem}.fg.webp${suffix}` : undefined,
    mg: layers?.mg ? `${stem}.mg.webp${suffix}` : undefined,
    bg: layers?.bg ? `${stem}.bg.webp${suffix}` : undefined,
    vfx: layers?.vfx ? `${stem}.vfx.webp${suffix}` : undefined,
    frame: layers?.frame ? `${stem}.frame.webp${suffix}` : undefined,
    fx: layers?.fx ? `${stem}.fx.webp${suffix}` : undefined,
    foilMask: layers?.foilMask ? `${stem}.foil-mask.webp${suffix}` : undefined,
    popoutBleed: typeof layers?.popoutBleed === 'number' ? layers.popoutBleed : 0.08,
  };
}
