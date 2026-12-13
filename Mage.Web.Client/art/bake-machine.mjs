#!/usr/bin/env node
/**
 * Atelier Machine Baker: paints, frames, decomposes, packs, and quality-gates
 * any Wave 6+ capsule machine defined under Mage.Server/src/main/resources/career/machines/<id>.json.
 *
 * Pipeline per card:
 *   1. Paint base illustration with Nano Banana 3 (passing canonical Scryfall art_crop as character ref
 *      alongside set style refs from art/style-refs.json, never shipping refs).
 *   2. Render authentic vector MTG frame via CardConjurer (m15, retro, extended, borderless, popout, diorama),
 *      exporting both composite card.png and transparent-window frame.png when needed.
 *   3. Extract pixel-aligned surface maps (depth, foil, emissive) from rendered card.png, plus
 *      single-call Nano Banana 3 4-layer decomposition (bg, mg, fg, vfx) for multi-plane Pop-Out / Diorama cards.
 *   4. Pack sibling WebPs via art/pack-fx.py into public/career-art/cardstyle/<set>/<slug>.*.
 *   5. Run art/quality-gate.py automatically to verify dimensions, budgets, contrast, masks, and RGBA cutouts.
 *
 * Usage:
 *   node art/bake-machine.mjs atelier-press [--set gilded-relics] [--only sol-ring]
 *                             [--backend auto|gemini|wavespeed] [--force]
 *                             [--skip-paint] [--skip-conjurer] [--skip-gate]
 */
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { renderConjurerCard } from './conjurer-render.mjs';
import { decomposeWithNanoBanana3, extractLayers } from './extract-layers.mjs';
import { draw, fetchCardRef, fetchRef, resolveBackend } from './wavespeed.mjs';

const ART = dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = resolve(ART, '../..');
const MACHINES_DIR = join(REPO_ROOT, 'Mage.Server/src/main/resources/career/machines');
const PUBLIC_CARDSTYLE = resolve(ART, '../public/career-art/cardstyle');
const STYLE_REFS_FILE = join(ART, 'style-refs.json');
const THEMES_FILE = join(ART, 'themes.json');

const FRAMED_TREATMENTS = new Set(['m15', 'extended', 'borderless', 'retro', 'showcase', 'popout', 'diorama']);

function parseCli(argv) {
  const opts = {
    machineId: null,
    sets: null,
    only: null,
    backend: 'auto',
    force: false,
    skipPaint: false,
    skipConjurer: false,
    skipGate: false,
    setCode: 'PMA',
    artist: 'Playmat Atelier',
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (!a.startsWith('--') && !opts.machineId) {
      opts.machineId = a;
    } else if (a === '--set') {
      opts.sets = new Set(argv[++i].split(',').filter(Boolean));
    } else if (a === '--only') {
      opts.only = new Set(argv[++i].split(',').filter(Boolean));
    } else if (a === '--backend') {
      opts.backend = argv[++i];
    } else if (a === '--force') {
      opts.force = true;
    } else if (a === '--skip-paint') {
      opts.skipPaint = true;
    } else if (a === '--skip-conjurer') {
      opts.skipConjurer = true;
    } else if (a === '--skip-gate') {
      opts.skipGate = true;
    } else if (a === '--set-code') {
      opts.setCode = argv[++i];
    } else if (a === '--artist') {
      opts.artist = argv[++i];
    } else {
      throw new Error(`Unknown argument: ${a}`);
    }
  }
  if (!opts.machineId) {
    throw new Error('Usage: node art/bake-machine.mjs <machine-id> [--set <set>] [--only <id|slug>] [--force]');
  }
  return opts;
}

function loadStyleRefs() {
  if (!existsSync(STYLE_REFS_FILE)) return {};
  return JSON.parse(readFileSync(STYLE_REFS_FILE, 'utf8'));
}

function loadThemesById() {
  if (!existsSync(THEMES_FILE)) return new Map();
  const list = JSON.parse(readFileSync(THEMES_FILE, 'utf8'));
  return new Map(list.map((t) => [t.id, t]));
}

/** Merge reusable theme defaults (from art/themes.json) when a set or item specifies `theme`. */
function resolveItemWithTheme(set, item, themesById) {
  const themeId = item.theme || set.theme;
  const theme = themeId ? themesById.get(themeId) : null;
  if (!theme) return { set, item };
  return {
    set: { ...set, style: set.style || theme.stylePrompt },
    item: {
      ...item,
      treatment: item.treatment || theme.treatment,
      frameVariant: item.frameVariant || theme.frameVariant,
      finish: item.finish || theme.recommendedFinish,
      foilPrompt: item.foilPrompt || theme.foilPromptHint,
      layers: item.layers || theme.layers,
    },
  };
}

function conjurerStyleOf(item) {
  if (item.frameVariant) return item.frameVariant;
  const treatment = item.treatment || 'full-art';
  if (treatment === 'showcase') return 'borderless';
  return treatment;
}

function aspectForTreatment(treatment) {
  // Standard M15 and Retro art boxes are wide (~4:3); Borderless, Extended, Pop-Out, and Diorama are vertical (3:4).
  if (treatment === 'm15' || treatment === 'retro') return '4:3';
  return '3:4';
}

function buildPaintPrompt(set, item, hasCardRef) {
  const treatment = item.treatment || 'full-art';
  const framing = treatment === 'popout' || treatment === 'diorama'
    ? 'Leave subtle headroom at the top for a card title bar and clean negative space along the bottom third so rules text stays readable, while keeping the focal subject crisp and well-separated from the background.'
    : treatment === 'm15' || treatment === 'retro'
      ? 'Compose tightly for a classic horizontal Magic: The Gathering art frame with strong focal clarity and atmospheric depth.'
      : 'Compose as a full-bleed trading card illustration with rich lighting, clean silhouette separation, and clear depth planes.';
  const refNote = hasCardRef
    ? `Use the first reference image as canonical subject and character likeness for "${item.card}" while repainting the entire scene from scratch in the target style. `
    : '';
  return [
    `${refNote}Magic: The Gathering trading card illustration of ${item.card}: ${item.subject}.`,
    `Style direction: ${set.style}.`,
    framing,
    'No text, no borders, no frames, no watermarks, no signatures.',
  ].join(' ');
}

async function paintBaseArt({ set, item, styleRefsMap, workDir, opts }) {
  const artPng = join(workDir, 'art.png');
  if (opts.skipPaint || (!opts.force && existsSync(artPng))) {
    if (existsSync(artPng)) {
      console.log(`  1/4 Reusing cached base painting (${artPng})`);
      return artPng;
    }
    throw new Error(`--skip-paint requested but missing ${artPng}`);
  }

  const refs = [];
  let hasCardRef = false;
  try {
    const cardRefPath = await fetchCardRef(item.card, item.cardRef);
    if (cardRefPath) {
      refs.push(cardRefPath);
      hasCardRef = true;
    }
  } catch (err) {
    console.warn(`  [warn] Could not fetch canonical card ref for ${item.card}: ${err.message}`);
  }

  const setRefs = styleRefsMap[set.id] || [];
  const styleRefDir = join(ART, '.refs', set.id);
  for (const refCode of setRefs.slice(0, 3)) {
    try {
      const p = await fetchRef(refCode, styleRefDir);
      if (p) refs.push(p);
    } catch (err) {
      console.warn(`  [warn] Could not fetch style ref ${refCode}: ${err.message}`);
    }
  }

  const prompt = buildPaintPrompt(set, item, hasCardRef);
  const aspect = aspectForTreatment(item.treatment || 'full-art');
  const backend = resolveBackend(opts.backend === 'auto' ? undefined : opts.backend);
  console.log(`  1/4 Painting base art (${aspect}, ${refs.length} ref(s), backend=${backend})...`);
  const result = await draw(prompt, refs, aspect, { backend, outPath: artPng });
  if (result?.url && !existsSync(artPng)) {
    const res = await fetch(result.url);
    if (!res.ok) throw new Error(`Failed downloading painted art: HTTP ${res.status}`);
    writeFileSync(artPng, Buffer.from(await res.arrayBuffer()));
  }
  if (!existsSync(artPng)) {
    throw new Error(`Expected painted art at ${artPng}`);
  }
  return artPng;
}

async function bakeCard({ machine, set, item, collectorNumber, styleRefsMap, opts }) {
  const slug = item.id.startsWith(`${set.id}-`) ? item.id.slice(set.id.length + 1) : item.id;
  const treatment = item.treatment || 'full-art';
  const finish = item.finish || 'matte';
  const layers = item.layers || {};
  const outDir = join(PUBLIC_CARDSTYLE, set.id);
  const workDir = join(ART, '.atelier-work', machine.id, set.id, slug);
  mkdirSync(workDir, { recursive: true });
  mkdirSync(outDir, { recursive: true });

  const finalBase = join(outDir, `${slug}.webp`);
  if (!opts.force && existsSync(finalBase)) {
    console.log(`[skip] ${item.id} (${item.card}) already baked (use --force to rebake)`);
    return;
  }

  console.log(`\n=== Baking ${item.id}: ${item.card} (${treatment} / ${finish}) ===`);

  // 1. Base painting
  const artPng = await paintBaseArt({ set, item, styleRefsMap, workDir, opts });

  // 2. Vector MTG frame via CardConjurer (skipped for frameless full-art)
  const cardPng = FRAMED_TREATMENTS.has(treatment) ? join(workDir, 'card.png') : artPng;
  const wantsFrame = Boolean(layers.frame);
  const framePng = wantsFrame ? join(workDir, 'frame.png') : null;

  if (FRAMED_TREATMENTS.has(treatment)) {
    const hasCached = existsSync(cardPng) && (!framePng || existsSync(framePng));
    if (opts.skipConjurer && hasCached) {
      console.log(`  2/4 Reusing cached CardConjurer frame (${conjurerStyleOf(item)})`);
    } else {
      console.log(`  2/4 Rendering CardConjurer frame (${conjurerStyleOf(item)})...`);
      await renderConjurerCard({
        cardName: item.card,
        artPath: artPng,
        style: conjurerStyleOf(item),
        outPath: cardPng,
        frameOutPath: framePng,
        setCode: opts.setCode,
        collectorNumber,
        artist: opts.artist,
      });
    }
  } else {
    console.log('  2/4 Frameless full-art treatment (skipping CardConjurer)');
  }

  // 3. Layer extraction
  const extracted = {};
  const surfaceTasks = [];
  if (layers.fx || layers.foilMask || finish !== 'matte') {
    surfaceTasks.push('depth', 'foil');
    if (finish === 'neon') surfaceTasks.push('emissive');
  }

  if (surfaceTasks.length > 0) {
    const artAspect = aspectForTreatment(treatment);
    console.log(`  3a/4 Extracting art-space surface maps (${surfaceTasks.join(', ')}, aspect=${artAspect})...`);
    Object.assign(extracted, await extractLayers({
      inputPath: artPng,
      outDir: workDir,
      tasks: surfaceTasks,
      foilPrompt: item.foilPrompt,
      emissivePrompt: item.foilPrompt,
      fgPrompt: item.fgPrompt,
      aspectRatio: artAspect,
      backend: opts.backend,
    }));
  }

  const wantsMultiPlane = Boolean(layers.mg || layers.vfx || layers.bg);
  if (wantsMultiPlane) {
    console.log('  3b/4 Running single-call Nano Banana 3 4-layer decomposition (bg, mg, fg, vfx)...');
    const decomposed = await decomposeWithNanoBanana3({
      inputPath: artPng,
      outDir: workDir,
      fgPrompt: item.fgPrompt || item.subject,
    });
    if (layers.bg && decomposed.bg) extracted.bg = decomposed.bg;
    if (layers.mg && decomposed.mg) extracted.mg = decomposed.mg;
    if (layers.fg && decomposed.fg) extracted.fg = decomposed.fg;
    if (layers.vfx && decomposed.vfx) extracted.vfx = decomposed.vfx;
  } else if (layers.fg) {
    console.log('  3b/4 Extracting transparent foreground cutout (fg)...');
    Object.assign(extracted, await extractLayers({
      inputPath: artPng,
      outDir: workDir,
      tasks: ['fg'],
      fgPrompt: item.fgPrompt || item.subject,
      backend: opts.backend,
    }));
  }

  // 4. Pack optimized sibling WebP files
  console.log(`  4/4 Packing WebPs -> ${outDir}/${slug}.*`);
  const packArgs = [
    join(ART, 'pack-fx.py'),
    '--slug', slug,
    '--out-dir', outDir,
    '--base', cardPng,
    '--treatment', treatment,
    '--art-space',
    '--art-source', artPng,
  ];
  if (extracted.foil) packArgs.push('--foil-mask', extracted.foil);
  if (extracted.depth) packArgs.push('--depth', extracted.depth);
  if (extracted.emissive) packArgs.push('--emissive', extracted.emissive);
  if (extracted.fg) packArgs.push('--fg', extracted.fg);
  if (extracted.mg) packArgs.push('--mg', extracted.mg);
  if (extracted.bg) packArgs.push('--bg', extracted.bg);
  if (extracted.vfx) packArgs.push('--vfx', extracted.vfx);
  if (framePng && existsSync(framePng)) packArgs.push('--frame', framePng);
  if (treatment === 'popout' || treatment === 'diorama') packArgs.push('--fade-rules');

  const pack = spawnSync('python3', packArgs, { stdio: 'inherit' });
  if (pack.status !== 0) {
    throw new Error(`pack-fx.py failed for ${item.id}`);
  }
}

async function main() {
  const opts = parseCli(process.argv.slice(2));
  const machinePath = join(MACHINES_DIR, `${opts.machineId}.json`);
  if (!existsSync(machinePath)) {
    throw new Error(`Machine file not found: ${machinePath}`);
  }
  const machine = JSON.parse(readFileSync(machinePath, 'utf8'));
  const styleRefsMap = loadStyleRefs();
  const themesById = loadThemesById();

  let index = 0;
  let baked = 0;
  for (const rawSet of machine.sets || []) {
    if (opts.sets && !opts.sets.has(rawSet.id)) {
      index += (rawSet.items || []).length;
      continue;
    }
    for (const rawItem of rawSet.items || []) {
      index += 1;
      const slug = rawItem.id.startsWith(`${rawSet.id}-`) ? rawItem.id.slice(rawSet.id.length + 1) : rawItem.id;
      if (opts.only && !opts.only.has(rawItem.id) && !opts.only.has(slug)) {
        continue;
      }
      const { set, item } = resolveItemWithTheme(rawSet, rawItem, themesById);
      const collectorNumber = String(index).padStart(3, '0');
      await bakeCard({ machine, set, item, collectorNumber, styleRefsMap, opts });
      baked += 1;
    }
  }

  if (baked === 0) {
    console.log('No cards matched the filter.');
    return;
  }

  if (!opts.skipGate) {
    console.log('\n=== Running Quality Gate ===');
    const gateArgs = [join(ART, 'quality-gate.py'), '--machine', opts.machineId];
    if (opts.sets) gateArgs.push('--set', [...opts.sets].join(','));
    if (opts.only) gateArgs.push('--only', [...opts.only].join(','));
    const reportPath = join(ART, '.atelier-work', opts.machineId, 'quality-report.json');
    gateArgs.push('--report', reportPath);
    const gate = spawnSync('python3', gateArgs, { stdio: 'inherit' });
    if (gate.status !== 0) {
      throw new Error(`Quality gate failed! See ${reportPath}`);
    }
  }
}

main().catch((err) => {
  console.error(err.message || err);
  process.exit(1);
});
