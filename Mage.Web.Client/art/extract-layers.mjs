#!/usr/bin/env node
/**
 * Offline AI layer, depth, and mask extraction for treated card styles.
 *
 * Combines:
 *  - WaveSpeed SAM 3 (wavespeed-ai/sam3-image) for semantic foil masks, emissive masks, and foreground cutouts
 *  - WaveSpeed Depth Anything v3 (wavespeed-ai/depth-anything-v3/image) for relative grayscale depth maps
 *  - Google Nano Banana 3 (gemini-nano-banana-3 via gemini-api CLI) for native RGBA foreground cutouts,
 *    inpainted diorama backgrounds, and local fallback depth/foil masks when WAVESPEED_API_KEY is unset.
 *
 * Usage:
 *   node art/extract-layers.mjs \
 *     --input path/to/art.png \
 *     --out-dir path/to/work \
 *     [--tasks depth,foil,emissive,fg,bg] \
 *     [--foil-prompt "gold trim, armor, glowing spell"] \
 *     [--emissive-prompt "fire, glowing eyes, arcane runes"] \
 *     [--fg-prompt "main creature and wings"] \
 *     [--backend auto|wavespeed|gemini]
 */
import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ART = dirname(fileURLToPath(import.meta.url));

const WAVESPEED_API = 'https://api.wavespeed.ai/api/v3';
const SAM3_SLUG = 'wavespeed-ai/sam3-image';
const DEPTH_SLUG = process.env.WAVESPEED_DEPTH_MODEL || 'wavespeed-ai/depth-anything-v3/image';
const NB3_MODEL = process.env.GEMINI_LAYER_MODEL || 'gemini-nano-banana-3';
const GEMINI_BIN = process.env.GEMINI_API_BIN || 'gemini-api';

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

function wsKey() {
  return process.env.WAVESPEED_API_KEY || '';
}

async function wsUpload(filePath) {
  const bytes = readFileSync(filePath);
  const contentType = filePath.endsWith('.png') ? 'image/png' : filePath.endsWith('.webp') ? 'image/webp' : 'image/jpeg';
  const ticketRes = await fetch(`${WAVESPEED_API}/media/uploads`, {
    method: 'POST',
    headers: { Authorization: `Bearer ${wsKey()}`, 'Content-Type': 'application/json' },
    body: JSON.stringify({ filename: filePath.split('/').pop(), size: bytes.length, content_type: contentType }),
  });
  if (!ticketRes.ok) throw new Error(`WaveSpeed upload ticket HTTP ${ticketRes.status}`);
  const ticket = (await ticketRes.json()).data;
  const putRes = await fetch(ticket.upload.url, {
    method: 'PUT',
    headers: ticket.upload.headers || { 'Content-Type': contentType },
    body: bytes,
  });
  if (!putRes.ok) throw new Error(`WaveSpeed PUT HTTP ${putRes.status}`);
  return ticket.download_url;
}

async function wsPredict(modelSlug, payload, timeoutMs = 150_000) {
  const res = await fetch(`${WAVESPEED_API}/${modelSlug}`, {
    method: 'POST',
    headers: { Authorization: `Bearer ${wsKey()}`, 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
  const body = await res.json().catch(() => ({}));
  if (!res.ok || (body.code && body.code !== 200)) {
    throw new Error(`WaveSpeed ${modelSlug} HTTP ${res.status}: ${body.message || JSON.stringify(body).slice(0, 200)}`);
  }
  const predId = body.data?.id;
  if (!predId) throw new Error(`WaveSpeed ${modelSlug} returned no prediction id`);
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    await sleep(2000);
    const pr = await fetch(`${WAVESPEED_API}/predictions/${predId}/result`, {
      headers: { Authorization: `Bearer ${wsKey()}` },
    });
    const pdata = (await pr.json().catch(() => ({}))).data || {};
    if (pdata.status === 'completed') {
      const outs = (pdata.outputs || []).map((o) => (typeof o === 'string' ? o : o?.url)).filter(Boolean);
      if (!outs.length) throw new Error(`WaveSpeed ${modelSlug} returned no outputs`);
      const dl = await fetch(outs[0]);
      if (!dl.ok) throw new Error(`Failed downloading output ${outs[0]}`);
      return Buffer.from(await dl.arrayBuffer());
    }
    if (pdata.status === 'failed' || pdata.status === 'cancelled') {
      throw new Error(`WaveSpeed ${modelSlug} ${pdata.status}: ${pdata.error || 'unknown error'}`);
    }
  }
  throw new Error(`WaveSpeed ${modelSlug} timed out`);
}

function runNanoBanana3({ prompt, inputPath, outPath, aspectRatio = '3:4', imageSize = '1K' }) {
  mkdirSync(dirname(outPath), { recursive: true });
  const args = [
    'image',
    prompt,
    '-m', NB3_MODEL,
    '--aspect-ratio', aspectRatio,
    '--image-size', imageSize,
    '--output-mime-type', 'image/png',
    '--out', outPath,
    '-i', inputPath,
  ];
  const res = spawnSync(GEMINI_BIN, args, { encoding: 'utf8' });
  if (res.status !== 0) {
    throw new Error(`gemini-api (${NB3_MODEL}) failed: ${(res.stderr || res.stdout || '').trim()}`);
  }
  const written = (res.stdout || '').trim().split('\n').pop()?.trim() || outPath;
  if (written !== outPath && existsSync(written)) {
    copyFileSync(written, outPath);
  }
  return outPath;
}

/**
 * Single-call Nano Banana 3 multi-layer decomposition via Gemini generateContent REST API.
 * Requests 4 mutually aligned full-canvas layers in ONE forward pass:
 *   Layer 0: inpainted far background (bg_raw.png)
 *   Layer 1: midground architecture / scenery (mg_raw.png, RGBA)
 *   Layer 2: hero foreground subject (fg_raw.png, RGBA)
 *   Layer 3: floating atmospheric VFX / light rays / particles (vfx_raw.png, RGBA)
 */
export async function decomposeWithNanoBanana3({
  inputPath,
  outDir,
  fgPrompt = 'main foreground character, wings, and weapon',
  mgPrompt = 'midground architecture, ruins, arches, or terrain elements',
  vfxPrompt = 'floating light rays, magical particles, sparks, mist, or glowing beams',
  aspectRatio = '3:4',
  imageSize = '1K',
}) {
  const apiKey = process.env.GEMINI_API_KEY;
  if (!apiKey) throw new Error('GEMINI_API_KEY is required for Nano Banana 3 multi-layer decomposition');
  mkdirSync(outDir, { recursive: true });
  const imgBytes = readFileSync(inputPath);
  const mime = inputPath.endsWith('.png') ? 'image/png' : inputPath.endsWith('.webp') ? 'image/webp' : 'image/jpeg';

  const prompt = [
    'Decompose this flat fantasy illustration into 4 distinct, mutually aligned full-canvas raster PNG layers in exact pixel registration:',
    'Layer 0: The clean far background (sky, distant horizon, backdrop) with all midground, foreground, and floating effects completely removed and seamlessly inpainted in the same art medium.',
    `Layer 1 (transparent RGBA PNG): ONLY the midground elements (${mgPrompt}) on a pure transparent alpha background.`,
    `Layer 2 (transparent RGBA PNG): ONLY the primary hero foreground subject (${fgPrompt}) on a pure transparent alpha background.`,
    `Layer 3 (transparent RGBA PNG): ONLY the floating atmospheric effects (${vfxPrompt}) on a pure transparent alpha background.`,
    'Return all 4 image layers in order (Layer 0 through Layer 3). Every layer must match the exact original framing, scale, and coordinates with zero text or borders.',
  ].join('\n');

  const res = await fetch(
    `https://generativelanguage.googleapis.com/v1beta/models/${NB3_MODEL}:generateContent`,
    {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', 'x-goog-api-key': apiKey },
      body: JSON.stringify({
        contents: [
          {
            role: 'user',
            parts: [
              { text: prompt },
              { inlineData: { mimeType: mime, data: imgBytes.toString('base64') } },
            ],
          },
        ],
        generationConfig: {
          responseModalities: ['TEXT', 'IMAGE'],
          imageConfig: { aspectRatio, imageSize },
        },
      }),
    },
  );
  const body = await res.json().catch(() => ({}));
  if (!res.ok) {
    throw new Error(`NB3 decompose HTTP ${res.status}: ${body.error?.message || JSON.stringify(body).slice(0, 260)}`);
  }
  const parts = body.candidates?.[0]?.content?.parts || [];
  const saved = [];
  const names = ['bg_raw.png', 'mg_raw.png', 'fg_raw.png', 'vfx_raw.png'];
  let idx = 0;
  for (const part of parts) {
    const inline = part.inlineData || part.inline_data;
    if (inline?.data) {
      const name = names[idx] || `layer_${idx}.png`;
      const dest = join(outDir, name);
      writeFileSync(dest, Buffer.from(inline.data, 'base64'));
      saved.push({ index: idx, name, path: dest, mimeType: inline.mimeType || inline.mime_type });
      idx++;
    }
  }
  const byKey = {
    bg: saved[0]?.path,
    mg: saved[1]?.path,
    fg: saved[2]?.path,
    vfx: saved[3]?.path,
  };
  return { count: saved.length, layers: saved, notes: parts.filter((p) => p.text).map((p) => p.text), ...byKey };
}

export async function extractLayers({
  inputPath,
  outDir,
  tasks = ['depth', 'foil'],
  foilPrompt = 'metallic gold filigree, reflective armor, glowing magic spell effects, energy highlights',
  emissivePrompt = 'glowing fire, luminous eyes, neon light, bright arcane runes',
  fgPrompt = 'main foreground creature, character, wings, and focal object',
  aspectRatio = '3:4',
  backend = 'auto',
}) {
  mkdirSync(outDir, { recursive: true });
  if (backend === 'local') {
    const run = spawnSync('python3', [join(ART, 'local_masks.py'), '--input', inputPath, '--out-dir', outDir, '--tasks', tasks.join(',')], {
      stdio: 'inherit',
    });
    if (run.status !== 0) throw new Error('local_masks.py failed');
    const outputs = {};
    if (tasks.includes('depth')) outputs.depth = join(outDir, 'depth.png');
    if (tasks.includes('foil')) outputs.foil = join(outDir, 'foil_mask.png');
    if (tasks.includes('emissive')) outputs.emissive = join(outDir, 'emissive_mask.png');
    if (tasks.includes('fg')) outputs.fg = join(outDir, 'fg_raw.png');
    if (tasks.includes('bg')) outputs.bg = join(outDir, 'bg_raw.png');
    return outputs;
  }
  const useWs = backend === 'wavespeed' || (backend === 'auto' && Boolean(wsKey()));
  let cdnUrl = null;
  const ensureUpload = async () => {
    if (!cdnUrl) cdnUrl = await wsUpload(inputPath);
    return cdnUrl;
  };

  const outputs = {};

  for (const task of tasks) {
    if (task === 'depth') {
      const dest = join(outDir, 'depth.png');
      if (useWs) {
        const bytes = await wsPredict(DEPTH_SLUG, { image: await ensureUpload() });
        writeFileSync(dest, bytes);
      } else {
        runNanoBanana3({
          inputPath,
          outPath: dest,
          aspectRatio,
          prompt:
            'Generate a clean, smooth grayscale relative depth map matching this exact artwork pixel-for-pixel in alignment and framing. '
            + 'Pure white (#ffffff) for the closest foreground elements, mid-gray for midground, pure black (#000000) for the farthest background sky or distance. '
            + 'No colors, no text, no borders, smooth depth gradients.',
        });
      }
      outputs.depth = dest;
    } else if (task === 'foil') {
      const dest = join(outDir, 'foil_mask.png');
      if (useWs) {
        const bytes = await wsPredict(SAM3_SLUG, {
          image: await ensureUpload(),
          prompt: foilPrompt,
          apply_mask: false,
        });
        writeFileSync(dest, bytes);
      } else {
        runNanoBanana3({
          inputPath,
          outPath: dest,
          aspectRatio,
          prompt:
            `Create a high-contrast black-and-white selective foil printing mask aligned pixel-for-pixel with this exact artwork. `
            + `Paint PURE WHITE (#ffffff) ONLY over: ${foilPrompt}. `
            + `Paint PURE BLACK (#000000) over all matte skin, cloth, stone, dirt, and dark background areas. `
            + `Strictly grayscale mask only, exact same composition and framing, no text or borders.`,
        });
      }
      outputs.foil = dest;
    } else if (task === 'emissive') {
      const dest = join(outDir, 'emissive_mask.png');
      if (useWs) {
        const bytes = await wsPredict(SAM3_SLUG, {
          image: await ensureUpload(),
          prompt: emissivePrompt,
          apply_mask: false,
        });
        writeFileSync(dest, bytes);
      } else {
        runNanoBanana3({
          inputPath,
          outPath: dest,
          aspectRatio,
          prompt:
            `Create a black-and-white emissive glow mask aligned pixel-for-pixel with this exact artwork. `
            + `Paint PURE WHITE (#ffffff) ONLY over self-illuminating light sources: ${emissivePrompt}. `
            + `Everything else must be PURE BLACK (#000000). Exact framing, no text.`,
        });
      }
      outputs.emissive = dest;
    } else if (task === 'fg') {
      const dest = join(outDir, 'fg_raw.png');
      if (useWs && backend === 'wavespeed') {
        const bytes = await wsPredict(SAM3_SLUG, {
          image: await ensureUpload(),
          prompt: fgPrompt,
          apply_mask: true,
        });
        writeFileSync(dest, bytes);
      } else {
        // Nano Banana 3 native transparent foreground isolation (or clean chroma key if opaque PNG returned).
        runNanoBanana3({
          inputPath,
          outPath: dest,
          prompt:
            `Isolate ONLY the foreground subject (${fgPrompt}) from this exact artwork at the exact same position, scale, and pixel alignment. `
            + `Remove the entire background cleanly to pure transparent alpha (or solid flat bright magenta #ff00ff background with zero spill if alpha is unavailable). `
            + `Keep every detail, brushstroke, and edge of the foreground subject identical to the input image.`,
        });
      }
      outputs.fg = dest;
    } else if (task === 'bg') {
      const dest = join(outDir, 'bg_raw.png');
      // Nano Banana 3 layer decomposition: cleanly remove foreground subject and inpaint occluded backdrop.
      runNanoBanana3({
        inputPath,
        outPath: dest,
        prompt:
          `Remove the foreground subject (${fgPrompt}) completely from this artwork and seamlessly inpaint the hidden background behind it, `
          + `matching the exact art medium, brushwork, lighting, palette, and perspective of the remaining scenery. `
          + `Keep all background architecture, sky, clouds, and horizon strictly identical in position. No text or borders.`,
      });
      outputs.bg = dest;
    }
  }

  return outputs;
}

function parseCli(argv) {
  const opts = { tasks: ['depth', 'foil'], backend: 'auto' };
  for (let i = 0; i < argv.length; i++) {
    const k = argv[i];
    if (k === '--input') opts.inputPath = argv[++i];
    else if (k === '--out-dir') opts.outDir = argv[++i];
    else if (k === '--tasks') opts.tasks = argv[++i].split(',').filter(Boolean);
    else if (k === '--foil-prompt') opts.foilPrompt = argv[++i];
    else if (k === '--emissive-prompt') opts.emissivePrompt = argv[++i];
    else if (k === '--fg-prompt') opts.fgPrompt = argv[++i];
    else if (k === '--backend') opts.backend = argv[++i];
    else throw new Error(`Unknown flag: ${k}`);
  }
  return opts;
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const opts = parseCli(process.argv.slice(2));
  if (!opts.inputPath || !opts.outDir) {
    console.error('Usage: node art/extract-layers.mjs --input <img.png> --out-dir <dir> [--tasks depth,foil,emissive,fg,bg]');
    process.exit(1);
  }
  extractLayers(opts)
    .then((outs) => console.log(JSON.stringify(outs, null, 2)))
    .catch((err) => {
      console.error(err.message || err);
      process.exit(1);
    });
}
