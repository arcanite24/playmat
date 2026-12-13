#!/usr/bin/env node
/**
 * Render official-style MTG vector frames over custom artwork via CardConjurer (same upstream repo
 * used by Prime Radiant's Folio/CardPress: github.com/joshbirnholz/cardconjurer), driven headlessly
 * with Playwright.
 *
 * Usage:
 *   node art/conjurer-render.mjs \
 *     --card "Sol Ring" \
 *     --art path/to/painting.png \
 *     --style m15|extended|extended_short|borderless|fullart|retro|popout|diorama \
 *     --out path/to/card.png \
 *     [--frame-out path/to/frame.png] \
 *     [--popout-fg path/to/fg.png] \
 *     [--set-code PM6] [--collector 001] [--artist "Playmat Atelier"]
 *
 * Uses CARDCONJURER_URL when set (e.g. http://cardconjurer sidecar), or automatically serves
 * art/.cardconjurer on an ephemeral localhost port.
 */
import { createServer } from 'node:http';
import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname, extname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from '@playwright/test';

const ART = dirname(fileURLToPath(import.meta.url));
const META_DIR = join(ART, '.meta');
const LOCAL_CC = join(ART, '.cardconjurer');

export const FRAME_STYLES = {
  m15: { autoFrame: 'M15RegularNew', label: 'M15 Framed' },
  standard: { autoFrame: 'M15RegularNew', label: 'M15 Framed' },
  extended: { autoFrame: 'M15BoxTopper', label: 'Extended Art' },
  extended_short: { autoFrame: 'M15ExtendedArtShort', label: 'Extended Art (Short)' },
  borderless: { autoFrame: 'Borderless', label: 'Borderless Framed' },
  fullart: { autoFrame: 'FullArtNew', label: 'Full Art Showcase' },
  retro: { autoFrame: 'Seventh', label: 'Retro Frame' },
  showcase: { autoFrame: 'Borderless', label: 'Showcase' },
  popout: { autoFrame: 'Borderless', label: '3D Pop-Out Borderless' },
  diorama: { autoFrame: 'Borderless', label: 'Layered Diorama' },
};

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'application/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.jpeg': 'image/jpeg',
  '.webp': 'image/webp',
  '.svg': 'image/svg+xml',
  '.woff': 'font/woff',
  '.woff2': 'font/woff2',
  '.ttf': 'font/ttf',
  '.otf': 'font/otf',
  '.json': 'application/json; charset=utf-8',
};

// 1x1 fully transparent PNG used to export a clean transparent-window CardConjurer frame layer.
const TRANSPARENT_1X1 = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAAC0lEQVQI12NgAAIAAAUAAeImBZsAAAAASUVORK5CYII=',
  'base64',
);

function startStaticServer(rootDir) {
  return new Promise((resolveServer, reject) => {
    const server = createServer((req, res) => {
      const reqPath = decodeURIComponent((req.url || '/').split('?')[0]);
      const rel = reqPath === '/' ? 'index.html' : reqPath.replace(/^\/+/, '');
      const full = resolve(rootDir, rel);
      if (!full.startsWith(resolve(rootDir))) {
        res.writeHead(403).end('Forbidden');
        return;
      }
      let target = full;
      if (existsSync(target) && statSync(target).isDirectory()) {
        target = join(target, 'index.html');
      }
      if (!existsSync(target)) {
        res.writeHead(404).end('Not found');
        return;
      }
      const ext = extname(target).toLowerCase();
      res.writeHead(200, { 'Content-Type': MIME[ext] || 'application/octet-stream' });
      res.end(readFileSync(target));
    });
    server.on('error', reject);
    server.listen(0, '127.0.0.1', () => {
      const addr = server.address();
      resolveServer({
        url: `http://127.0.0.1:${addr.port}`,
        close: () => new Promise((done) => server.close(() => done())),
      });
    });
  });
}

function slugOf(name) {
  return name.toLowerCase().replace(/['’]/g, '').replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');
}

export async function fetchScryfallCard(cardName) {
  mkdirSync(META_DIR, { recursive: true });
  const cachePath = join(META_DIR, `${slugOf(cardName)}.json`);
  if (existsSync(cachePath) && statSync(cachePath).size > 100) {
    return JSON.parse(readFileSync(cachePath, 'utf8'));
  }
  const headers = { 'User-Agent': 'PlaymatAtelier/1.0', Accept: 'application/json' };
  // Prefer a canonical in-universe Magic printing (avoids Universes Beyond flavor text / set symbols).
  const query = `!"${cardName}" -is:ub -is:promo lang:en`;
  const searchRes = await fetch(
    `https://api.scryfall.com/cards/search?q=${encodeURIComponent(query)}&order=released&dir=desc`,
    { headers },
  );
  let data = null;
  if (searchRes.ok) {
    const body = await searchRes.json();
    const list = body.data || [];
    data = list.find((c) => c.layout === 'normal' && c.image_uris?.art_crop) || list[0] || null;
  }
  if (!data) {
    const url = `https://api.scryfall.com/cards/named?exact=${encodeURIComponent(cardName)}`;
    const res = await fetch(url, { headers });
    if (!res.ok) throw new Error(`Scryfall lookup failed for "${cardName}": HTTP ${res.status}`);
    data = await res.json();
  }
  writeFileSync(cachePath, JSON.stringify(data, null, 2));
  return data;
}

export async function renderConjurerCard({
  cardName,
  artPath,
  style = 'm15',
  outPath,
  frameOutPath = null,
  popoutFgPath = null,
  setCode = 'PMX',
  collectorNumber = '001',
  artist = 'Playmat Atelier',
  cardconjurerUrl = process.env.CARDCONJURER_URL || '',
}) {
  const styleInfo = FRAME_STYLES[style] || FRAME_STYLES.m15;
  const autoFrameId = styleInfo.autoFrame;
  const cardJson = await fetchScryfallCard(cardName);

  let localServer = null;
  let baseUrl = cardconjurerUrl.replace(/\/+$/, '');
  if (!baseUrl) {
    if (!existsSync(join(LOCAL_CC, 'index.html'))) {
      throw new Error(
        `CardConjurer not found at ${LOCAL_CC}. Set CARDCONJURER_URL or clone https://github.com/joshbirnholz/cardconjurer.git into art/.cardconjurer.`,
      );
    }
    localServer = await startStaticServer(LOCAL_CC);
    baseUrl = localServer.url;
  }

  const artBytes = readFileSync(artPath);
  const artExt = extname(artPath).toLowerCase();
  const artMime = artExt === '.png' ? 'image/png' : artExt === '.webp' ? 'image/webp' : 'image/jpeg';
  const popoutBytes = popoutFgPath && existsSync(popoutFgPath) ? readFileSync(popoutFgPath) : null;

  const patchedCard = {
    ...cardJson,
    image_uris: {
      ...(cardJson.image_uris || {}),
      art_crop: `${baseUrl}/__playmat_art__.png`,
    },
  };

  const browser = await chromium.launch({
    headless: true,
    args: ['--no-sandbox', '--disable-dev-shm-usage'],
  });

  try {
    const context = await browser.newContext({ viewport: { width: 1280, height: 900 } });
    await context.addInitScript(
      `window.localStorage.setItem('autoFrame', ${JSON.stringify(autoFrameId)});`
      + `window.localStorage.setItem('autoframe-always-nyx', 'false');`,
    );
    const page = await context.newPage();

    let serveTransparentArt = false;
    await page.route('**/__playmat_art__.png*', async (route) => {
      if (serveTransparentArt) {
        await route.fulfill({ status: 200, contentType: 'image/png', body: TRANSPARENT_1X1 });
      } else {
        await route.fulfill({ status: 200, contentType: artMime, body: artBytes });
      }
    });
    if (popoutBytes) {
      await page.route('**/__playmat_popout__.png*', async (route) => {
        await route.fulfill({ status: 200, contentType: 'image/png', body: popoutBytes });
      });
    }

    await page.goto(`${baseUrl}/`, { waitUntil: 'networkidle', timeout: 45_000 });
    await page.waitForFunction(
      () => typeof importCard === 'function'
        && typeof autoFrame === 'function'
        && typeof drawCard === 'function'
        && window.card && window.card.text && window.card.text.type,
      null,
      { timeout: 30_000 },
    );

    const drawPass = async ({ transparentOnly, includePopout }) => {
      serveTransparentArt = transparentOnly;
      return page.evaluate(
        async ({ cardObj, autoFrameId: afId, artUrl, popoutUrl, setCode: sc, collectorNumber: cn, artist: artCredit, transparentOnly: isTrans, includePopout: withPopout }) => {
          const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
          if (document.fonts?.ready) {
            await document.fonts.ready;
            await Promise.all([
              document.fonts.load('40px belerenb'),
              document.fonts.load('40px belerenbsc'),
              document.fonts.load('40px mplantin'),
              document.fonts.load('40px mplantini'),
              document.fonts.load('40px gothammedium'),
              document.fonts.load('40px relay'),
            ].map((p) => p.catch(() => {})));
          }
          const afSel = document.querySelector('#autoFrame');
          if (afSel) {
            afSel.value = afId;
            localStorage.setItem('autoFrame', afId);
          }
          card.noCorners = true;
          const roundedEl = document.querySelector('#rounded-corners');
          if (roundedEl) roundedEl.checked = false;

          importCard([cardObj]);
          await sleep(1000);
          if (afSel) afSel.value = afId;
          if (typeof autoFrame === 'function') autoFrame();
          await sleep(1200);

          const artUrlBust = `${artUrl}?t=${Date.now()}-${isTrans ? 't' : 'a'}`;
          if (typeof uploadArt === 'function') {
            uploadArt(artUrlBust, 'autoFit');
          } else if (typeof art !== 'undefined') {
            art.src = artUrlBust;
          }
          await new Promise((done) => {
            let settled = false;
            const finish = () => { if (!settled) { settled = true; done(); } };
            if (typeof art !== 'undefined') {
              art.addEventListener('load', finish, { once: true });
              art.addEventListener('error', finish, { once: true });
              if (art.complete && art.src?.includes('__playmat_art__')) finish();
            }
            setTimeout(finish, 5000);
          });
          if (typeof autoFitArt === 'function') autoFitArt();

          const enableCol = document.querySelector('#enableCollectorInfo');
          if (enableCol) enableCol.checked = true;
          const cnFmt = /^\d+$/.test(String(cn)) ? String(cn).padStart(3, '0') : String(cn);
          const setEl = document.querySelector('#info-set');
          const numEl = document.querySelector('#info-number');
          const rarEl = document.querySelector('#info-rarity');
          const langEl = document.querySelector('#info-language');
          const artEl = document.querySelector('#info-artist');
          const yrEl = document.querySelector('#info-year');
          if (numEl) numEl.value = cnFmt;
          if (rarEl) rarEl.value = String(cardObj.rarity || 'r').slice(0, 1).toUpperCase();
          if (setEl) setEl.value = String(sc || cardObj.set || 'PMX').toUpperCase();
          if (langEl) langEl.value = 'EN';
          if (artEl) artEl.value = artCredit || cardObj.artist || 'Playmat Atelier';
          if (yrEl) yrEl.value = '2026';

          if (typeof drawFrames === 'function') await drawFrames();
          if (typeof drawTextBuffer === 'function') drawTextBuffer();
          if (typeof bottomInfoEdited === 'function') await bottomInfoEdited();
          await sleep(600);

          card.noCorners = true;
          await new Promise((done) => {
            window.cardDrawingPromiseResolver = done;
            drawCard();
            setTimeout(done, 1500);
          });

          if (isTrans && typeof cardContext !== 'undefined' && typeof artContext !== 'undefined') {
            // Re-composite frames, text, and set symbol onto a clean transparent canvas (omitting opaque card backing).
            cardContext.clearRect(0, 0, cardCanvas.width, cardCanvas.height);
            if (typeof frameCanvas !== 'undefined') cardContext.drawImage(frameCanvas, 0, 0, cardCanvas.width, cardCanvas.height);
            if (typeof textCanvas !== 'undefined') cardContext.drawImage(textCanvas, 0, 0, cardCanvas.width, cardCanvas.height);
            if (typeof watermarkCanvas !== 'undefined') cardContext.drawImage(watermarkCanvas, 0, 0, cardCanvas.width, cardCanvas.height);
            if (typeof bottomInfoCanvas !== 'undefined') cardContext.drawImage(bottomInfoCanvas, 0, 0, cardCanvas.width, cardCanvas.height);
          }

          if (withPopout && popoutUrl && typeof art !== 'undefined' && typeof drawArt === 'function' && typeof artCanvas !== 'undefined' && typeof cardContext !== 'undefined') {
            const popUrlBust = `${popoutUrl}?t=${Date.now()}`;
            await new Promise((done) => {
              let settled = false;
              const finish = () => { if (!settled) { settled = true; done(); } };
              art.addEventListener('load', finish, { once: true });
              art.addEventListener('error', finish, { once: true });
              art.src = popUrlBust;
              setTimeout(finish, 4000);
            });
            if (art.complete && art.naturalWidth > 0) {
              artContext.clearRect(0, 0, artCanvas.width, artCanvas.height);
              drawArt();
              const tmp = document.createElement('canvas');
              tmp.width = cardCanvas.width;
              tmp.height = cardCanvas.height;
              const tctx = tmp.getContext('2d');
              tctx.drawImage(artCanvas, 0, 0, tmp.width, tmp.height);
              tctx.globalCompositeOperation = 'destination-in';
              const grad = tctx.createLinearGradient(0, tmp.height * 0.46, 0, tmp.height * 0.56);
              grad.addColorStop(0, 'rgba(255,255,255,1)');
              grad.addColorStop(1, 'rgba(255,255,255,0)');
              tctx.fillStyle = grad;
              tctx.fillRect(0, 0, tmp.width, tmp.height);
              cardContext.drawImage(tmp, 0, 0);
            }
          }

          return cardCanvas.toDataURL('image/png');
        },
        {
          cardObj: patchedCard,
          autoFrameId,
          artUrl: `${baseUrl}/__playmat_art__.png`,
          popoutUrl: popoutBytes ? `${baseUrl}/__playmat_popout__.png` : null,
          setCode,
          collectorNumber,
          artist,
          transparentOnly,
          includePopout,
        },
      );
    };

    const compositeDataUrl = await drawPass({ transparentOnly: false, includePopout: Boolean(popoutBytes) });
    if (!compositeDataUrl.startsWith('data:image/png;base64,')) {
      throw new Error('CardConjurer returned invalid PNG data URL');
    }
    mkdirSync(dirname(outPath), { recursive: true });
    writeFileSync(outPath, Buffer.from(compositeDataUrl.split(',', 2)[1], 'base64'));

    if (frameOutPath) {
      const frameDataUrl = await drawPass({ transparentOnly: true, includePopout: false });
      mkdirSync(dirname(frameOutPath), { recursive: true });
      writeFileSync(frameOutPath, Buffer.from(frameDataUrl.split(',', 2)[1], 'base64'));
    }

    await context.close();
  } finally {
    await browser.close();
    if (localServer) await localServer.close();
  }
}

function parseCli(argv) {
  const opts = {};
  for (let i = 0; i < argv.length; i++) {
    const k = argv[i];
    if (k === '--card') opts.cardName = argv[++i];
    else if (k === '--art') opts.artPath = argv[++i];
    else if (k === '--style') opts.style = argv[++i];
    else if (k === '--out') opts.outPath = argv[++i];
    else if (k === '--frame-out') opts.frameOutPath = argv[++i];
    else if (k === '--popout-fg') opts.popoutFgPath = argv[++i];
    else if (k === '--set-code') opts.setCode = argv[++i];
    else if (k === '--collector') opts.collectorNumber = argv[++i];
    else if (k === '--artist') opts.artist = argv[++i];
    else if (k === '--url') opts.cardconjurerUrl = argv[++i];
    else throw new Error(`Unknown flag: ${k}`);
  }
  return opts;
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const opts = parseCli(process.argv.slice(2));
  if (!opts.cardName || !opts.artPath || !opts.outPath) {
    console.error('Usage: node art/conjurer-render.mjs --card <name> --art <path> --style <style> --out <png> [--frame-out <png>]');
    process.exit(1);
  }
  renderConjurerCard(opts)
    .then(() => console.log(`Rendered ${opts.cardName} (${opts.style || 'm15'}) -> ${opts.outPath}`))
    .catch((err) => {
      console.error(err.message || err);
      process.exit(1);
    });
}
