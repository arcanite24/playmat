#!/usr/bin/env node
/**
 * Apply any reusable Playmat Atelier Theme from art/themes.json to any Magic card.
 *
 * Usage:
 *   node art/render-theme.mjs --list
 *   node art/render-theme.mjs --card "Lightning Bolt" --theme comic-panel [--subject "..."] [--finish halftone] [--out-set theme-lab]
 */
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { renderConjurerCard } from './conjurer-render.mjs';
import { decomposeWithNanoBanana3, extractLayers } from './extract-layers.mjs';
import { draw, fetchCardRef, resolveBackend } from './wavespeed.mjs';

const ART = dirname(fileURLToPath(import.meta.url));
const THEMES_PATH = join(ART, 'themes.json');
const PUBLIC_CARDSTYLE = resolve(ART, '../public/career-art/cardstyle');

function loadThemes() {
  return JSON.parse(readFileSync(THEMES_PATH, 'utf8'));
}

function slugOf(name) {
  return name.toLowerCase().replace(/['’]/g, '').replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');
}

function parseCli(argv) {
  const opts = {
    list: false,
    card: null,
    theme: null,
    subject: null,
    finish: null,
    outSet: 'atelier-themes',
    backend: 'gemini',
    force: false,
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--list') opts.list = true;
    else if (a === '--card') opts.card = argv[++i];
    else if (a === '--theme') opts.theme = argv[++i];
    else if (a === '--subject') opts.subject = argv[++i];
    else if (a === '--finish') opts.finish = argv[++i];
    else if (a === '--out-set') opts.outSet = argv[++i];
    else if (a === '--backend') opts.backend = argv[++i];
    else if (a === '--force') opts.force = true;
    else throw new Error(`Unknown flag: ${a}`);
  }
  return opts;
}

async function main() {
  const opts = parseCli(process.argv.slice(2));
  const themes = loadThemes();
  if (opts.list) {
    for (const t of themes) {
      console.log(`${t.id.padEnd(20)} ${t.name.padEnd(24)} treatment=${t.treatment.padEnd(10)} finish=${t.recommendedFinish.padEnd(12)} (${t.inspiration})`);
    }
    return;
  }
  if (!opts.card || !opts.theme) {
    throw new Error('Usage: node art/render-theme.mjs --card "<Card Name>" --theme <theme-id> [--list]');
  }
  const theme = themes.find((t) => t.id === opts.theme);
  if (!theme) {
    throw new Error(`Unknown theme "${opts.theme}". Run with --list to see all ${themes.length} themes.`);
  }

  const slug = `${slugOf(opts.card)}-${theme.id}`;
  const finish = opts.finish || theme.recommendedFinish;
  const treatment = theme.treatment;
  const workDir = join(ART, '.atelier-work', 'themes', slug);
  const outDir = join(PUBLIC_CARDSTYLE, opts.outSet);
  mkdirSync(workDir, { recursive: true });
  mkdirSync(outDir, { recursive: true });

  const artPng = join(workDir, 'art.png');
  if (opts.force || !existsSync(artPng)) {
    const refs = [];
    try {
      const cardRef = await fetchCardRef(opts.card);
      if (cardRef) refs.push(cardRef);
    } catch (err) {
      console.warn(`[warn] No canonical card ref for ${opts.card}: ${err.message}`);
    }
    const subject = opts.subject || `iconic reimagining of ${opts.card} preserving canonical subject identity`;
    const prompt = [
      refs.length ? `Use the reference image as canonical character and subject likeness for "${opts.card}", repainted completely from scratch in the target style.` : '',
      `Magic: The Gathering trading card illustration of ${opts.card}: ${subject}.`,
      `Theme style direction (${theme.name}): ${theme.stylePrompt}.`,
      'No text, no borders, no frames, no signatures, no watermarks.',
    ].filter(Boolean).join(' ');
    const backend = resolveBackend(opts.backend);
    console.log(`1/4 Painting ${opts.card} in theme "${theme.name}" (${theme.aspect}, backend=${backend})...`);
    const res = await draw(prompt, refs, theme.aspect, { backend, outPath: artPng });
    if (res?.url && !existsSync(artPng)) {
      const dl = await fetch(res.url);
      writeFileSync(artPng, Buffer.from(await dl.arrayBuffer()));
    }
  } else {
    console.log(`1/4 Reusing cached base painting ${artPng}`);
  }

  const cardPng = join(workDir, 'card.png');
  const framePng = theme.layers?.frame ? join(workDir, 'frame.png') : null;
  console.log(`2/4 Rendering CardConjurer frame (${theme.frameVariant || treatment})...`);
  await renderConjurerCard({
    cardName: opts.card,
    artPath: artPng,
    style: theme.frameVariant || treatment,
    outPath: cardPng,
    frameOutPath: framePng,
    setCode: 'PMT',
    collectorNumber: '001',
    artist: `Atelier · ${theme.name}`,
  });

  const surfaceTasks = ['depth', 'foil', ...(finish === 'neon' ? ['emissive'] : [])];
  console.log(`3a/4 Extracting art-space maps (${surfaceTasks.join(', ')}, aspect=${theme.aspect})...`);
  const extracted = await extractLayers({
    inputPath: artPng,
    outDir: workDir,
    tasks: surfaceTasks,
    foilPrompt: theme.foilPromptHint,
    emissivePrompt: theme.foilPromptHint,
    aspectRatio: theme.aspect,
    backend: opts.backend,
  });

  if (theme.layers?.mg || theme.layers?.vfx || theme.layers?.bg) {
    console.log('3b/4 Running single-call Nano Banana 3 4-layer decomposition...');
    const decomposed = await decomposeWithNanoBanana3({
      inputPath: artPng,
      outDir: workDir,
      fgPrompt: opts.card,
    });
    Object.assign(extracted, {
      bg: theme.layers.bg ? decomposed.bg : undefined,
      mg: theme.layers.mg ? decomposed.mg : undefined,
      fg: theme.layers.fg ? decomposed.fg : undefined,
      vfx: theme.layers.vfx ? decomposed.vfx : undefined,
    });
  }

  console.log(`4/4 Packing WebPs -> ${outDir}/${slug}.*`);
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
  if (pack.status !== 0) throw new Error(`pack-fx.py failed for ${slug}`);
  console.log(`\nDone! Baked ${opts.card} in theme "${theme.id}" -> ${outDir}/${slug}.webp`);
}

main().catch((err) => {
  console.error(err.message || err);
  process.exit(1);
});
