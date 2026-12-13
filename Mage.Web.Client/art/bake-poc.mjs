#!/usr/bin/env node
/**
 * Bake the 5-card Atelier Proof-of-Concept set showcasing five distinct card treatments:
 *   1. Sol Ring                 -> m15       (gilded spot-foil + depth)
 *   2. Lightning Bolt           -> retro     (traditional foil + depth)
 *   3. Rhystic Study            -> extended  (etched / galaxy + depth)
 *   4. Atraxa, Praetors' Voice  -> popout    (3D Pop-Out borderless + gilded + depth + fg cutout)
 *   5. Command Tower            -> diorama   (multi-layer shadowbox: inpainted bg + transparent frame + fg + depth)
 *
 * Uses existing Playmat custom paintings as sources so before/after comparisons are apples-to-apples.
 *
 * Usage:
 *   node art/bake-poc.mjs [--only sol-ring,atraxa-praetors-voice] [--backend auto|wavespeed|gemini] [--force]
 */
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { renderConjurerCard } from './conjurer-render.mjs';
import { extractLayers } from './extract-layers.mjs';

const ART = dirname(fileURLToPath(import.meta.url));
const PUBLIC_CARDSTYLE = resolve(ART, '../public/career-art/cardstyle');
const OUT_DIR = join(PUBLIC_CARDSTYLE, 'atelier-poc');
const WORK_ROOT = join(ART, '.atelier-work', 'poc');

const POC_CARDS = [
  {
    slug: 'sol-ring',
    card: 'Sol Ring',
    sourceArt: join(PUBLIC_CARDSTYLE, 'clockwork-atelier', 'sol-ring.webp'),
    treatment: 'm15',
    conjurerStyle: 'm15',
    finish: 'gilded',
    rarity: 'rare',
    collectorNumber: '001',
    tasks: ['depth', 'foil'],
    foilPrompt: 'brass finger ring, glowing miniature sun, golden gears, and warm metallic highlights',
    fadeRules: false,
  },
  {
    slug: 'lightning-bolt',
    card: 'Lightning Bolt',
    sourceArt: join(PUBLIC_CARDSTYLE, 'pulp-inferno', 'lightning-bolt.webp'),
    treatment: 'retro',
    conjurerStyle: 'retro',
    finish: 'foil',
    rarity: 'rare',
    collectorNumber: '002',
    tasks: ['depth', 'foil', 'emissive'],
    foilPrompt: 'jagged red-gold lightning bolt, electric arcs, storm sky glow, and card border',
    emissivePrompt: 'bright red-gold lightning bolt core and sparks',
    fadeRules: false,
  },
  {
    slug: 'rhystic-study',
    card: 'Rhystic Study',
    sourceArt: join(PUBLIC_CARDSTYLE, 'astral-constellation', 'rhystic-study.webp'),
    treatment: 'extended',
    conjurerStyle: 'extended',
    finish: 'etched',
    rarity: 'rare',
    collectorNumber: '003',
    tasks: ['depth', 'foil'],
    foilPrompt: 'brass astrolabe, gold-leaf constellation lines, luminous star threads, and lantern light',
    fadeRules: false,
  },
  {
    slug: 'atraxa-praetors-voice',
    card: "Atraxa, Praetors' Voice",
    sourceArt: join(WORK_ROOT, 'atraxa-praetors-voice', 'painted_nb3.png'),
    treatment: 'popout',
    conjurerStyle: 'popout',
    finish: 'gilded',
    rarity: 'mythic',
    collectorNumber: '004',
    tasks: ['depth', 'foil', 'fg'],
    foilPrompt: 'stained-glass gothic rose window sunlight, golden-amber rays, gilded frame crown, polished porcelain armor edges, and metallic halberd blade',
    fgPrompt: 'Atraxa Phyrexian four-armed winged angel figure, sweeping skeletal wings, crescent headdress, and bladed spear in foreground',
    fadeRules: true,
  },
  {
    slug: 'command-tower',
    card: 'Command Tower',
    sourceArt: join(PUBLIC_CARDSTYLE, 'astral-constellation', 'command-tower.webp'),
    treatment: 'diorama',
    conjurerStyle: 'diorama',
    finish: 'lenticular',
    rarity: 'mythic',
    collectorNumber: '005',
    tasks: ['depth', 'foil', 'emissive', 'fg', 'bg'],
    foilPrompt: 'five colored starlight beams, gold constellation arcs, starry night sky, and glowing spire crown',
    emissivePrompt: 'five converging starlight beams and glowing tower crown',
    fgPrompt: 'central stone observatory spire tower and its glowing crown',
    fadeRules: true,
  },
];

function parseCli(argv) {
  const opts = { only: null, backend: 'auto', force: false, skipConjurer: false };
  for (let i = 0; i < argv.length; i++) {
    const k = argv[i];
    if (k === '--only') opts.only = new Set(argv[++i].split(',').filter(Boolean));
    else if (k === '--backend') opts.backend = argv[++i];
    else if (k === '--force') opts.force = true;
    else if (k === '--skip-conjurer') opts.skipConjurer = true;
    else throw new Error(`Unknown flag: ${k}`);
  }
  return opts;
}

async function bakeOne(spec, opts) {
  const workDir = join(WORK_ROOT, spec.slug);
  mkdirSync(workDir, { recursive: true });
  mkdirSync(OUT_DIR, { recursive: true });

  const finalBase = join(OUT_DIR, `${spec.slug}.webp`);
  if (!opts.force && existsSync(finalBase)) {
    console.log(`[skip] ${spec.slug} already baked (use --force to rebake)`);
    return;
  }

  console.log(`\n=== Baking ${spec.card} (${spec.treatment} / ${spec.finish}) ===`);
  if (!existsSync(spec.sourceArt)) {
    throw new Error(`Missing source art: ${spec.sourceArt}`);
  }

  // 1. Render authentic vector MTG frame via CardConjurer first (so masks align pixel-for-pixel with the final card!)
  const cardPng = join(workDir, 'card.png');
  const framePng = spec.treatment === 'diorama' ? join(workDir, 'frame.png') : null;
  const hasCachedFrame = existsSync(cardPng) && (!framePng || existsSync(framePng));
  if (opts.skipConjurer && hasCachedFrame) {
    console.log(`  1/3 Reusing cached CardConjurer frame (${spec.conjurerStyle})`);
  } else {
    console.log(`  1/3 Rendering CardConjurer frame (${spec.conjurerStyle})...`);
    await renderConjurerCard({
      cardName: spec.card,
      artPath: spec.sourceArt,
      style: spec.conjurerStyle,
      outPath: cardPng,
      frameOutPath: framePng,
      setCode: 'PMA',
      collectorNumber: spec.collectorNumber,
      artist: 'Playmat Atelier',
    });
  }

  // 2. Extract AI layers:
  //    - Surface maps (depth, foil, emissive) run on the rendered card face so M15/Retro/Extended art boxes align 1:1.
  //    - Foreground cutouts & inpainted backdrops (fg, bg) run on the full-bleed artwork for clean 3D Pop-Out / Diorama.
  const surfaceTasks = spec.tasks.filter((t) => t === 'depth' || t === 'foil' || t === 'emissive');
  const artTasks = spec.tasks.filter((t) => t === 'fg' || t === 'bg');
  let extracted = {};
  if (surfaceTasks.length) {
    console.log(`  2a/3 Extracting surface maps (${surfaceTasks.join(', ')}) aligned to rendered card...`);
    Object.assign(extracted, await extractLayers({
      inputPath: cardPng,
      outDir: workDir,
      tasks: surfaceTasks,
      foilPrompt: spec.foilPrompt,
      emissivePrompt: spec.emissivePrompt,
      fgPrompt: spec.fgPrompt,
      backend: opts.backend,
    }));
  }
  if (artTasks.length) {
    console.log(`  2b/3 Extracting full-bleed 3D planes (${artTasks.join(', ')}) from artwork...`);
    Object.assign(extracted, await extractLayers({
      inputPath: spec.sourceArt,
      outDir: workDir,
      tasks: artTasks,
      foilPrompt: spec.foilPrompt,
      emissivePrompt: spec.emissivePrompt,
      fgPrompt: spec.fgPrompt,
      backend: opts.backend,
    }));
  }

  // For full-card treatments (m15, retro, extended), align masks against the rendered card face
  // when needed, or reuse the extracted art masks cleanly.
  console.log(`  3/3 Packing WebP assets -> ${OUT_DIR}/${spec.slug}.*`);
  const packArgs = [
    join(ART, 'pack-fx.py'),
    '--slug', spec.slug,
    '--out-dir', OUT_DIR,
    '--base', cardPng,
  ];
  if (extracted.foil) packArgs.push('--foil-mask', extracted.foil);
  if (extracted.depth) packArgs.push('--depth', extracted.depth);
  if (extracted.emissive) packArgs.push('--emissive', extracted.emissive);
  if (extracted.fg) packArgs.push('--fg', extracted.fg);
  if (extracted.bg) packArgs.push('--bg', extracted.bg);
  if (framePng && existsSync(framePng)) packArgs.push('--frame', framePng);
  if (spec.fadeRules) packArgs.push('--fade-rules');

  const pack = spawnSync('python3', packArgs, { stdio: 'inherit' });
  if (pack.status !== 0) throw new Error(`pack-fx.py failed for ${spec.slug}`);
}

async function main() {
  const opts = parseCli(process.argv.slice(2));
  const selected = opts.only ? POC_CARDS.filter((c) => opts.only.has(c.slug)) : POC_CARDS;
  for (const spec of selected) {
    await bakeOne(spec, opts);
  }
  const manifest = POC_CARDS.map((spec) => ({
    id: `atelier-poc-${spec.slug}`,
    slug: spec.slug,
    card: spec.card,
    treatment: spec.treatment,
    finish: spec.finish,
    rarity: spec.rarity,
    layers: {
      fg: spec.tasks.includes('fg'),
      bg: spec.tasks.includes('bg'),
      frame: spec.treatment === 'diorama',
      fx: true,
      foilMask: true,
      popoutBleed: spec.tasks.includes('fg') ? 0.08 : undefined,
    },
  }));
  writeFileSync(join(OUT_DIR, 'manifest.json'), JSON.stringify(manifest, null, 2));
  console.log(`\nDone! Manifest written to ${join(OUT_DIR, 'manifest.json')}`);
}

main().catch((err) => {
  console.error(err.message || err);
  process.exit(1);
});
