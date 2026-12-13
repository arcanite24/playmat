import type { CardFinish, CardTreatment } from './types';

export interface AtelierTheme {
  id: string;
  name: string;
  es: string;
  inspiration: string;
  accent: string;
  treatment: CardTreatment;
  recommendedFinish: CardFinish;
  alternateFinish: CardFinish;
  conjurerPack: string;
  summary: string;
}

/**
 * Reusable Playmat Atelier Signature Themes (synced with art/themes.json).
 * Any card or capsule set can target a theme id to reuse its visual language,
 * CardConjurer frame preset, and shader finish pairing.
 */
export const ATELIER_THEMES: readonly AtelierTheme[] = [
  {
    id: 'comic-panel',
    name: 'Silver Age Comic Book',
    es: 'Cómic Edad de Plata',
    inspiration: 'MTG Comic Showcase / Kirby & Mignola',
    accent: '#d94136',
    treatment: 'borderless',
    recommendedFinish: 'halftone',
    alternateFinish: 'coldfoil',
    conjurerPack: 'packShowcasePanel',
    summary: 'Heavy India-ink brushwork, chiaroscuro spotting, gouache color flats, and Ben-Day chrome flashes.',
  },
  {
    id: 'kaladesh-invention',
    name: 'Brass Masterpiece',
    es: 'Obra maestra de latón',
    inspiration: 'MTG Kaladesh Masterpiece Inventions',
    accent: '#c8953c',
    treatment: 'm15',
    recommendedFinish: 'goldleaf',
    alternateFinish: 'gilded',
    conjurerPack: 'packInvention',
    summary: 'Swirling Renaissance brass filigree, burnished copper clockwork, and glowing turquoise aether veins.',
  },
  {
    id: 'mystical-archive',
    name: 'Illuminated Archive',
    es: 'Archivo iluminado',
    inspiration: 'MTG Strixhaven Mystical Archive',
    accent: '#b57d2e',
    treatment: 'borderless',
    recommendedFinish: 'goldleaf',
    alternateFinish: 'etched',
    conjurerPack: 'packMysticalArchive',
    summary: 'Medieval illuminated manuscript meets Japanese gold-leaf calligraphy curls and vermilion lacquer seals.',
  },
  {
    id: 'stained-cathedral',
    name: 'Cathedral Stained Glass',
    es: 'Vitral de catedral',
    inspiration: 'MTG Dominaria United Stained Glass',
    accent: '#5d4da8',
    treatment: 'borderless',
    recommendedFinish: 'prismatic',
    alternateFinish: 'shattered',
    conjurerPack: 'packDMUStainedGlass',
    summary: 'Backlit leaded mosaic glass in ruby, sapphire, emerald, and amber with refractive jewel caustics.',
  },
  {
    id: 'neon-cyber',
    name: 'Neon Ink Ukiyo-e',
    es: 'Tinta neón Ukiyo-e',
    inspiration: 'MTG Kamigawa Neon Dynasty & Neon Ink',
    accent: '#00c2d1',
    treatment: 'borderless',
    recommendedFinish: 'neon',
    alternateFinish: 'starlight',
    conjurerPack: 'packNeoNeon',
    summary: 'Cyberpunk sumi-ink woodblock print with blazing electric cyan, magenta, and gold self-lit accents.',
  },
  {
    id: 'oil-phyrexia',
    name: 'Obsidian Oil Slick',
    es: 'Óleo obsidiana',
    inspiration: 'MTG Phyrexia Oil Slick Raised Foil',
    accent: '#6c3fa8',
    treatment: 'borderless',
    recommendedFinish: 'oilslick',
    alternateFinish: 'coldfoil',
    conjurerPack: 'packOilSlick',
    summary: 'Pitch-black obsidian matte ink sculpture with glossy thin-film petrol rainbow interference on reliefs.',
  },
  {
    id: 'art-deco-gilded',
    name: 'Gilded Art Deco',
    es: 'Art Déco dorado',
    inspiration: 'MTG New Capenna Gilded Foil',
    accent: '#c9a045',
    treatment: 'extended',
    recommendedFinish: 'coldfoil',
    alternateFinish: 'gilded',
    conjurerPack: 'packSNCGilded',
    summary: '1920s stepped onyx and emerald marble geometry with sunburst brass arches and cold-foil mirror metal.',
  },
  {
    id: 'storybook-fable',
    name: 'Illuminated Storybook',
    es: 'Cuento ilustrado',
    inspiration: 'MTG Eldraine Storybook & Enchanting Tales',
    accent: '#3f7d58',
    treatment: 'extended',
    recommendedFinish: 'confetti',
    alternateFinish: 'fingerprint',
    conjurerPack: 'packStorybook',
    summary: 'Arthur Rackham sepia ink crosshatching, mossy watercolor glazes, and suspended fae prism flakes.',
  },
  {
    id: 'silver-noir',
    name: 'Silver Screen Noir',
    es: 'Cine negro plateado',
    inspiration: 'MTG Double Feature & Selective-Color Noir',
    accent: '#8c96a6',
    treatment: 'retro',
    recommendedFinish: 'ghost',
    alternateFinish: 'shattered',
    conjurerPack: 'packDoubleFeature',
    summary: '1930s monochrome expressionist cinema lighting with one blazing accent hue and alabaster ghost relief.',
  },
  {
    id: 'anime-manga',
    name: 'Hyper-Rare Anime',
    es: 'Anime hiperraro',
    inspiration: 'MTG Japan Showcase / One Piece / Pokemon SIR',
    accent: '#d64e8c',
    treatment: 'popout',
    recommendedFinish: 'fingerprint',
    alternateFinish: 'starlight',
    conjurerPack: 'packJapanShowcase',
    summary: 'Theatrical anime key-visual with 4-layer 3D pop-out depth and SIR engraved topographic contour foil.',
  },
];
