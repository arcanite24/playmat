#!/usr/bin/env node
/**
 * Bundle-size budget for the new app (index.html), measured gzipped from the last `vite build`:
 *   entry    the app's own entry chunk (main-*.js)
 *   initial  everything the first page load downloads: the entry plus its static imports (vendor chunks)
 *   app      every JS chunk the app can load, lazy screens included
 *
 * Budgets sit about 15% above the sizes when they were set; raise them deliberately, in the same change
 * that grows the bundle. Usage: npm run build && node scripts/check-bundle-size.mjs [--json]
 */
import { readFileSync, readdirSync, existsSync } from 'node:fs';
import { join } from 'node:path';
import { gzipSync } from 'node:zlib';

// reset 2026-10-09 when the legacy client was deleted, from entry 62.2 kB, initial 191.8 kB, app 278.1 kB:
// modules the legacy client shared with the app (deck storage, protocol helpers) moved from shared chunks
// into the entry, so the entry grew while the first load shrank
// app raised 2026-10-09 from 306 kB for M5 (admin console, about page, event variants, report dialog, deck sync),
// all lazy chunks; the Events screen became lazy to keep the entry under budget
// app raised 2026-10-09 from 322 kB for B082 (internationalization): the Spanish catalog is a lazy chunk of its own
// (6.4 kB), downloaded only by players who use Spanish; the Settings dialog went lazy, so the entry shrank 3.7 kB
// app raised 2026-10-09 from 336 kB: first for the rest of M6 (spectator broadcast mode, practice tools, the guided
// first game, playmat settings, state patches, the PWA update prompt; measured 340.6 kB), then for M7 Career (about
// 14.5 kB of lazy Career screens and their messages, 2.7 kB more Spanish catalog). The entry only gained the Home
// entry point and its two messages
// app raised 2026-10-09 from 372 kB for M9 Career modes (campaign map, puzzle book, gauntlet, solo sealed and draft,
// weekly challenge): about 29.3 kB of lazy chunks, most of it their English and Spanish messages; on top of M8's
// Career progress screens (371.8 kB on their branch) with about 4 kB of headroom for the merge. The modes share one
// route in the entry (+0.3 kB)
// entry raised 2026-10-09 from 68 kB: the generated RPC client lives in the entry, and M9 added 18 Career mode
// methods to it; with M8 and M9 merged the entry measured 68.2 kB
// 2026-10-09 (playtest fixes, budgets unchanged): the icons the entry uses load with it (vendor-lucide), and icons only
// lazy screens use share one lazy chunk (vite.config.ts) instead of two dozen tiny ones; with both playtest branches
// merged: entry 65.8 kB, initial 199.5 kB, app 402.7 kB
// app raised 2026-10-09 from 405 kB for M10 (Career as a game: its own shell and HUD, the hub, opponent ladder, versus,
// results scene, pack opening, binder, ceremonies, menu navigation, synthesized cues and music, opponent voices in the
// match): about 18.6 kB of lazy Career chunks and their English and Spanish messages, measured 421.3 kB. The entry gained
// the /career layout route (+0.3 kB, 66.1 kB)
// app raised 2026-10-09 from 425 kB for the M10 polish (the shop as a counter of drawn booster packs, the new pack
// opening, the progress screen as a reward road, medal case and locker): lazy Career chunks and their messages,
// measured 426.7 kB
// app raised 2026-10-09 from 432 kB for M11 (the academy: its hall and school pages, lessons and trials on the node
// card, the deck list, the in-game lesson coach and the sideboarding note, with their English and Spanish messages),
// measured 433.8 kB
// app raised 2026-10-09 from 438 kB for the painted art (the Art component and its fallbacks, the painted-art setting,
// keyword effects on permanents, the pack showcase and peek, the card picker filter); the pictures themselves are in
// public/ and not counted, measured 438.2 kB
// app raised 2026-10-11 to 443 kB for the card back picker (its 17 choices named in English and Spanish), measured 442.1 kB
// entry raised 2026-10-11 from 69 kB and app from 443 kB for M12 (contributors server): sign-in learned invite links,
// Ask for access, Sign in with GitHub and the server notice (the sign-in screen is in the entry), and the generated RPC
// client gained 15 methods; the admin Access and Audit pages are lazy. Measured entry 69.9 kB, app 448.1 kB
// app raised 2026-10-11 from 450 kB for M13 (staff roles): the account menu asks for the player's role, the admin
// console's side nav, Staff page and reason prompts (lazy), measured 450.5 kB
// app raised 2026-10-11 from 455 kB for M14 (accounts): the admin Accounts and Feedback pages (lazy) and Send
// feedback in the account menu (a lazy dialog), measured 454.3 kB
// entry raised 2026-10-12 from 71 kB for M16 (performance): Home says when every game slot of the server is busy
// (a polled serverInfo query and its message); measured entry 71.2 kB
// app raised 2026-10-13 from 460 kB for M21 (ship from GitHub): the version in About and Settings, and the "What's new"
// dialog with its release notes reader (lazy, with its English and Spanish messages); the entry gained only its host
// (+0.2 kB, 71.6 kB). Measured app 460.3 kB
// entry raised from 72 kB and app from 465 kB 2026-10-14 for M20 and M21 merged (email confirmation, Turnstile, privacy
// and terms, account export and deletion): the generated RPC client and the sign-in form's agreement grew the entry;
// the email banner and the Turnstile widget went lazy to keep it to +1 kB. Measured entry 72.6 kB, app 471.3 kB
// app raised 2026-10-13 from 480 kB for M22 (supporting the server): the goal bar, the /support page, the thank-you
// dialog, supporter pickers and settings, the look sync, opponents' looks in the match, the admin Support tab, and
// their English and Spanish messages, all lazy. The entry gained the generated RPC methods, the supporter sleeve's drawn
// back and the lazy hooks (+1.3 kB). Measured entry 73.9 kB, app 487.2 kB
// app raised 2026-10-14 from 492 kB for pets: three.js and its glTF loader (154 kB) in one lazy chunk, PetScene,
// downloaded only when a player with a pet sits at the table; the entry is unchanged. Measured app 646.3 kB
// entry raised 2026-10-15 from 75 kB for Settings, Cosmetics (the locker for everyone): master already measured 74.998 kB,
// and the new code is all lazy (the locker, its tab); the entry only gains chunk-name churn (+7 bytes gzipped).
// Measured entry 75.0 kB, app 650.8 kB
// entry raised 2026-10-21 from 75.5 kB, initial from 212 kB and app from 665 kB for single player (S001–S050: saved
// games, what-if, assists, ghosts, adaptive AI, the matchup lab, puzzles, inbox, and their English and Spanish messages,
// all lazy). The entry gained the generated RPC client's solo methods and the free-play opponent helpers the play store
// uses; Home's saved games went lazy so the Career progress model stays out of it (-3.6 kB). Measured entry 77.5 kB,
// initial 212.0 kB, app 714.5 kB
// entry raised 2026-10-21 from 78 kB and app from 720 kB for progression everywhere (M24, M25: the Career deck on the
// server, Show progression, the progress header and its drawer, Today on Home, the welcome, the rewards beat after
// games, the match menu's quest tracker, levels on plates and lists, the profile's progression, the admin panel; their
// English and Spanish messages). All of it is lazy; the entry gains the rail's Career link, the header's lazy imports
// and the generated RPC client's new methods. Measured entry 78.0 kB, initial 212.3 kB, app 724.1 kB
// raised 2026-10-21 from entry 79, initial 214 and app 740 kB for the wardrobe and the chase (M27, M28: the cosmetics
// catalog, the locker redone, plate frames, companions, emotes, battlefield touches, land styles, the achievement hall,
// showcase badges, moments). The entry gains the catalog store, which the sleeve and cloth lookups read synchronously;
// the rest is lazy. Measured entry 80.2 kB, initial 214.5 kB, app 746.2 kB
// raised 2026-10-21 from entry 81, initial 216, app 755 for M29-M33 (the capsule machines): card styles show wherever
// a card face does, so the style lookup and the face's overlay load with the entry, as do the four capsule RPC methods;
// the shop, the pull sequence and their messages are lazy. Measured entry 83.4 kB, initial 217.6 kB, app 762.5 kB
// app raised 2026-10-23 from 765 kB for keyboard play (Space and Enter, Alt for options, number keys for the hand and
// choices, focus kept inside each choice): match code, lazy with the match screen; merged with the AI deck pool, mana
// symbol buttons and table cosmetics, which left master at 764.9 kB. Measured app 767.7 kB
// raised 2026-10-23 from entry 84, initial 218, app 768 for drawn icons in place of emoji: avatars show their sigil
// as an icon (eight lucide icons and thirteen drawn creatures) and flags as text badges, and the avatar is in the
// header, so the sigils load with the entry. Measured entry 84.6 kB, initial 219.7 kB, app 769.2 kB
// app raised 2026-10-27 from 772 kB for the capsule item showcase (a board item up close: the turn, light and foil
// by rarity, the flight in and out of its slot) and the painted capsule machine (the globe's capsule physics, the
// machine and the pull sequence's opening and light), all lazy with the capsule shop. Measured app 781.5 kB
// initial raised 2026-10-30 from 220 kB for card pictures that retry after a failed load (CardFace, on every
// board). Measured initial 220.0 kB
// app raised 2026-10-30 from 784 kB for the deck builder's mana value columns, lazy with the deck builder. Measured
// app 785.0 kB
// app raised 2026-10-30 from 786 kB for the combat estimate (who dies and the damage that gets through, while declaring
// attackers and blockers): match code, lazy with the match screen. Measured app 788.7 kB
// app raised 2026-10-30 from 790 kB for keyword explanations where they are printed (about 150 glossary entries, a
// tooltip of our own so Radix's positioning stays off the first page) and counters as symbols. Measured app 792.6 kB
// app raised 2026-10-30 from 794 kB when the Decks screen went lazy (its own route chunk, like the other screens):
// the entry measured 85.0 kB on master and drops 11.5 kB, the first load 12.6 kB; the app total gains about 3.7 kB of
// chunk overhead for the modules the split shares. Measured entry 73.5 kB, initial 207.6 kB, app 798.6 kB
// entry raised 2026-11-04 from 85 kB and app from 803 kB for OIDC sign-in (the provider button, the /auth/oidc
// catch, the naming mode, the provider-only screen, oidcStart/oidcFinish): re-based onto the 2026-10-30 raises
// above. Measured entry 74.5 kB, initial 208.8 kB, app 803.2 kB
// app raised 2026-11-07 from 803 kB for signature spell effects and token art (#226): the effects table (about 450
// cards) and its sixteen primitives with their CSS, lazy with the match screen; the token art picker in Settings and
// the deck builder, the look carrying the choices, and their English and Spanish messages. Measured app 815.6 kB
// OIDC sign-in merged onto that 2026-11-08: measured entry 75.5 kB, initial 209.8 kB, app 817.1 kB, inside both raises
// app raised 2026-11-08 from 818 kB for the match-feel batch (#248 steady hand, #235 multi-mana auto-pay, #227 ability
// source marks), all in the lazy match chunk: measured 818.4 kB
// app raised 2026-11-08 from 818 kB for the UI and Gauntlet fixes (#203, #249, #250): the deck builder's card close-up
// and its magnifier, the log's pin and outside-click close, the Gauntlet map's legend, with their English and Spanish
// messages; all lazy with their screens. Measured app 820.1 kB
// both on master together 2026-11-08: the match-feel batch, Match size and the UI and Gauntlet fixes, measured app 821.6 kB
// app raised 2026-11-11 from 824 kB (master measured 824.0) for deck management (#167 cover picker, #200 tags and
// drafts, #198 only-these-colors, #137 shared decks): the cover dialog, the shelf filter and organizer, the shared
// decks list, with their English and Spanish messages; the dialogs are lazy with the deck screens. Measured app 830.8 kB
// app raised 2026-11-11 from 824 kB for notifications and presence (#208, #209, #229, #195): notification kinds in
// Settings, the table-join watch in the shell, the status picker and the player directory in the lazy lobby drawer,
// with their English and Spanish messages. Measured initial 212.0 kB, app 827.4 kB
// both on master together 2026-11-12: deck management and notifications and presence, measured initial 213.3 kB, app 834.2 kB
// app raised 2026-11-15 from 837 kB for the event join retry (#401): master already measured at the 837 kB edge, and
// joinWithRetry in the events store tipped it to 837.5 kB
// app raised 2026-11-17 from 840 kB for combat animations (#413): the strike planner, the swing and recoil motion and
// the new Vfx effects with their styles, all in the lazy match chunk. Measured app 845.5 kB
// app raised 2026-11-18 from 848 kB for swings that reach their target: master had grown to the edge since, and the box
// sweep in combatMotion (lazy match chunk) tipped it to 848.1 kB
// app raised 2026-11-19 from 850 kB for match pacing and animation performance (the paced queue, the view timeline,
// composited combat motion and the warmed audio, nearly all in the lazy match chunk). Measured app 850.0 kB
// app raised 2026-11-19 from 853 kB for Ranked (#431): the Ranked screen, its model and data, and the en/es strings, all
// in lazy Career chunks. Measured app 856.1 kB
// app raised 2026-11-19 from 859 kB for Home widgets (#432): the board, Customize and 16 widgets, each its own lazy
// chunk (a widget loads only when it's on the board), with their English and Spanish messages. Measured entry
// 81.0 kB, initial 216.9 kB (both under budget), app 875.3 kB
// app raised 2026-11-19 from 878 kB for the Career League (#433): the League screen, its data and model in a lazy
// Career chunk, and the en/es strings. Measured app 881.4 kB
// app raised 2026-11-19 from 884 kB for the League deck builder (#433): its screen, the craft banner and build store in
// a lazy chunk, League lines in two Home widgets, and the en/es strings. Measured app 885.7 kB
// app raised 2026-11-19 from 888 kB for ladder seasons (#434): the season line and stamps, the season-end ceremony and
// the Season widget (its own lazy chunk), and the en/es strings. Measured app 888.1 kB
// app raised 2026-11-20 from 891 kB for phase 6 (#435) and the Ranked polish: Bo3, Modern and Limited rank strings, and
// Ranked's first-visit intro (en/es) in the lazy Career chunk. Measured app 891.8 kB
// app raised 2026-11-21 from 894 kB for the admin console's Self-play tab (#462): its page in the lazy admin chunk.
// Measured app 894.6 kB
// app raised 2026-11-22 from 897 kB for Career multi-deck saving and human-hosted event controls (#469): lazy Career
// and Events chunks plus their en/es strings. Measured app 898.2 kB
// app raised 2026-11-22 from 902 kB for web UX quick wins (#467 draft card zoom, #427 view board after game end,
// #416 AI opponent deck name, #408 missing playset filter & counter, #407 day/night indicator & rules hint,
// #423 earlier-turn dialog clarity): all in lazy screen chunks plus en/es strings. Measured app 902.8 kB
// app raised 2026-11-22 from 906 kB for AI deck pool controls (#383), How to play & formats guide (#468), and era /
// multi-set card filters (#236): lazy GuideScreen, AiDeckPicker and DeckBuilder era panel plus en/es strings.
// Measured entry 82.0 kB, initial 217.9 kB (both under budget), app 915.6 kB
// app raised 2026-11-25 from 920 kB for the deck editor redesign (#513): stacks and grid views, card menu, maybeboard,
// categories and undo, all in the lazy DeckBuilder chunk plus en/es strings. Measured entry 82.5 kB, initial 219.3 kB
// (both under budget), app 928.2 kB
// app raised 2026-11-26 from 932 kB for Mana@Home S3 (public /swarm tracker, leaderboards, teams, contributor
// profiles, transparency log, and admin Swarm tab), all in lazy SwarmScreen and AdminScreen chunks. Measured entry
// 83.1 kB, initial 219.9 kB (both under budget), app 940.2 kB
// app raised 2026-11-26 from 944 kB for the AI Ranked overhaul (RankedDeckPicker modal, season analytics, milestones,
// Living Mythic standings, opponent deck inspection, and en/es strings), all in lazy Career chunks. Measured entry
// 83.2 kB, initial 219.9 kB (both under budget), app 949.5 kB
// app raised 2026-11-26 from 954 kB for the Coin Cosmetics Boutique, Waves 2-3 capsule cabinet configs, and Phase 2
// Commander Career (track-aware Career Hub, 6 Commander precons & free gift modal, format-aware Career Deck Builder
// with color-identity and Pick Commander filters, Commander packs/precons shop tabs, quest focus, and en/es strings),
// all in lazy Career chunks. Measured entry 83.4 kB, initial 220.2 kB (both under budget), app 960.8 kB
// app raised 2026-11-26 from 965 kB for Phases 3-5 (Commander Ranked/League/Pod UI, Pauper/Brawl/Legacy/Limited tabs,
// Commanders of the Spire Gauntlet, Hordes 2.0, Archenemy mode screen, MatchStage PlaneBanner, and en/es strings),
// all in lazy Career and Match chunks. Measured entry 83.4 kB, initial 220.2 kB (both under budget), app 968.5 kB
// app raised 2026-11-26 from 975 kB for Phase 6 & stretch completion (Companion Bond evolution UI, procedural 3D pet rigs
// and accessories, Command-Zone frames, Two-Headed Giant screen, SchemeBanner overlay, Curator's Picks 20% off Boutique,
// mixed-kind capsule views for Waves 4-5, and en/es strings). Measured entry 83.5 kB, initial 220.3 kB, app 980.4 kB
// app raised 2026-11-27 from 985 kB for Ko-fi feedback batch (multiplayer AttackGroups target picker, commander damage
// toggle, multi-defender combat colors & breakdown, multi-effect stack target clarity, unlocked cosmetic earn criteria,
// PrintingPicker favorites & filter, and binder all-printings mode), all in lazy screen chunks plus en/es strings.
// Measured entry 83.5 kB, initial 220.3 kB (both under budget), app 989.4 kB
// app raised 2026-11-27 from 992 kB for gamepad controller support (#480): lazy gamepad chunk loaded on first
// controller connection plus match shortcuts strings (en/es) and focus markers. Measured entry 83.7 kB, initial
// 220.4 kB (both under budget), app 992.4 kB
// app raised 2026-12-01 from 996 kB for match/deckbuilder QOL and the redesigned /swarm tracker with interactive
// EloChart (lineage filtering, split 0-win floor lane, CI95 readout), all in lazy screen chunks. Measured entry
// 84.2 kB, initial 221.0 kB (both under budget), app 1002.9 kB
// budgets raised 2026-12-01 for in-browser Mana@Home neural AI (catalog, OPFS model store, WebGPU/WASM worker,
// pure-local offline solo transport, model picker, settings benchmark tab, and login/solo offline entry).
// Measured entry 86.1 kB, initial 222.9 kB, app 1017.5 kB
// app raised 2026-12-06 from 1025 kB for unified customizable keyboard, mouse, and gamepad controls (keybind model
// and store, lazy Controls settings tab, gamepad capture hook, live shortcuts dialog, and en/es messages).
// Measured entry 86.4 kB, initial 223.1 kB, app 1027.5 kB
// budgets raised 2026-12-12 for custom card treatments and Atelier finishes (19 WebGL2 + CSS finishes, multi-plane
// 3D pop-out and exploded layer inspector, living TableLightScope and board/hand micro-tilt, InteractiveCardStage,
// Legacy Archive capsule vault, and cardStyleFx setting). Measured entry 93.4 kB, initial 230.4 kB, app 1055.1 kB
// app raised 2026-12-17 from 1065 kB for the lazy /updates screen (bento announcements hub, DiscordMark, and en/es
// strings). Measured entry 95.3 kB, initial 232.3 kB (both under budget), app 1066.1 kB
// entry/initial raised 2026-12-17 for zero-flash card image pipeline (CardFace decode-before-swap and cross-size
// fallback, LRU decoded bitmap retention in imageCache, pure cached lookup in ImageResolver). Measured entry 96.8 kB,
// initial 233.9 kB, app 1068.8 kB
// app raised 2026-12-17 from 1072 kB for production Wave 6+ Atelier Press FoilBoosterRip pull sequence, prestige
// collector storefront card with live 3-card preview fan, Pull 5 pack option, and en/es strings (all in lazy
// CapsuleShopScreen and PullSequence chunks). Measured entry 96.8 kB, initial 233.9 kB, app 1076.3 kB
// app raised 2026-12-29 from 1080 kB for floating-pool auto-pay, Cabal Coffers rejection, and clarified Academy
// shop lock copy (measured app 1080.0 kB).
// app raised 2026-12-30 from 1084 kB for the lazy Cosmetic Collection catalogue (/collection), its filter/sort model,
// EN/ES copy, and the dramatic Commander Cast overlay, battlefield slam, and audio fanfare (entry 97.8 kB and initial
// 234.9 kB unchanged; measured app 1098.1 kB).
// app raised 2026-12-30 from 1102 kB for combat feel and desync fixes (scattered weight-scaled damage numbers, total
// combat badge, directional hit streaks and clash sparks, lingering departed combat/spell cards, step-by-step life
// updates, and delayed lethal OUT; entry 97.9 kB and initial 234.9 kB unchanged; measured app 1103.6 kB).
// app raised 2026-12-30 from 1106 kB for fast-resolve repeated stack effects (stackBatch.ts, Settings toggle + EN/ES
// copy, accelerated burst VFX/bolts, auto-pass batching, and compact stack grouping; entry 97.9 kB and initial 235.0 kB
// unchanged; measured app 1106.8 kB).
// app raised 2026-12-30 from 1108 kB for the Arena-style ESC match pause menu (dialog layout, quick sound toggle,
// EN/ES strings, and shortcuts entry; entry 97.9 kB and initial 235.0 kB unchanged; measured app 1108.6 kB).
// app raised 2026-12-30 from 1110 kB for the lazy DeckInspectView workspace shared by Ranked opponent decks and
// Campaign deck lists (Commander spotlight, visual grid / list toggle, mana curve, card preview, DFC flip, filter,
// clipboard copy, and EN/ES copy; entry 98.0 kB and initial 235.0 kB ok; measured app 1114.8 kB).
// app raised 2026-12-30 from 1116 kB for the signature & everyday board VFX overhaul (authored SVG silhouettes,
// curved Bezier siphon/psychic tethers, directional flame comet, cataclysm sweep, and board feedback upgrades in the
// lazy MatchStage chunk; entry 98.0 kB and initial 235.0 kB unchanged; measured app 1120.2 kB).
// app raised 2026-12-30 from 1122 kB for grouped drag-and-drop card & trigger ordering (cardOrder.ts, useBatchOrder.ts,
// CardOrderPicker with pointer/keyboard reordering, shortcut sorts, and batch submission in the lazy MatchStage chunk;
// entry 98.0 kB and initial 235.0 kB unchanged; measured app 1125.6 kB).
// entry raised 2026-12-30 from 98 kB and app from 1127 kB for the standalone /challenges hub, /challenges/:mode route,
// free-deck Weekly Challenge selector, and EN/ES copy (measured entry 98.3 kB, initial 235.3 kB, app 1131.5 kB).
// app raised 2026-12-30 from 1134 kB for the Admin UI overhaul (grouped sidebar, inbox quick-jump header,
// live badges, and FeedbackPage filters/search/triage cards in the lazy AdminScreen chunk; entry 98.6 kB and
// initial 235.7 kB stay within budget; measured app 1137.6 kB).
// app raised 2027-01-01 from 1138 kB for the reworked fire and tendrils signature VFX in the lazy MatchStage
// chunk (#683: gradient flame comet, wake, optical detonation, obsidian rift wisps, death sigil reticle, and
// deduplicated LinGrad/FlareCrossDefs helpers; entry 98.7 kB and initial 235.7 kB stay within budget;
// measured app 1139.5 kB).
// app raised 2027-01-01 from 1142 kB for live client-error fixes (lazy serverReporter noise filter & stale-chunk
// recovery, Safari-safe regexes, keybind guards) and open feedback UX (#17 proliferate bulk-select, #15 stack scale
// slider and unreactable action hold, #5 priority-pass chips on StackZone; entry 98.8 kB and initial 235.8 kB stay
// within budget; measured app 1143.6 kB).
const BUDGET_KB = {
  // Raised from 99 after Career Ranked/League overhaul (#707: measured entry 99.0 kB).
  entry: 100,
  // Raised from 236 for LoginScreen inner sheet wrapper (#668: +0.03 kB, measured initial 236.01 kB).
  initial: 237,
  // Raised for Challenges 2HG/Archenemy/History Log/Avatar fixes (#701: 1142.7 kB),
  // web-errors-ux (1144.8 kB), token/land piles (#699: 1145.6 kB), Career Ranked/League
  // overhaul (#707: 1152.3 kB), and Wave 2 lazy MatchStage UI (CombatAttackersBar,
  // SchemeBanner, Hordes Challenge Victory, PromptText guard, tableRace, WASM trap recovery).
  app: 1157,
};

const dist = new URL('../dist/', import.meta.url).pathname;
const manifestPath = join(dist, '.vite', 'manifest.json');
if (!existsSync(manifestPath)) {
  console.error(`No build manifest at ${manifestPath}. Run \`npm run build\` first.`);
  process.exit(2);
}
const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));

const gzipCache = new Map();
function gzipKb(file) {
  if (!gzipCache.has(file)) gzipCache.set(file, gzipSync(readFileSync(join(dist, file))).length / 1024);
  return gzipCache.get(file);
}

/** JS files reachable from a manifest key, through static imports and (optionally) dynamic ones. */
function reachable(key, { dynamic }) {
  const seen = new Set();
  const files = new Set();
  const visit = (name) => {
    if (seen.has(name)) return;
    seen.add(name);
    const chunk = manifest[name];
    if (!chunk) return;
    if (chunk.file.endsWith('.js')) files.add(chunk.file);
    for (const next of chunk.imports ?? []) visit(next);
    if (dynamic) for (const next of chunk.dynamicImports ?? []) visit(next);
  };
  visit(key);
  return [...files];
}

const sum = (files) => files.reduce((total, file) => total + gzipKb(file), 0);

const entry = manifest['index.html'];
if (!entry?.isEntry) {
  console.error('index.html is not an entry in the build manifest.');
  process.exit(2);
}
const initialFiles = reachable('index.html', { dynamic: false });
const appFiles = reachable('index.html', { dynamic: true });
const allFiles = readdirSync(join(dist, 'assets')).filter((file) => file.endsWith('.js')).map((file) => `assets/${file}`);

const measured = {
  entry: gzipKb(entry.file),
  initial: sum(initialFiles),
  app: sum(appFiles),
};

const rows = [
  ['entry', `${entry.file}`, measured.entry, BUDGET_KB.entry],
  ['initial', `${initialFiles.length} chunks`, measured.initial, BUDGET_KB.initial],
  ['app', `${appFiles.length} chunks`, measured.app, BUDGET_KB.app],
  ['all dist JS', `${allFiles.length} chunks`, sum(allFiles), null],
];

if (process.argv.includes('--json')) {
  console.log(JSON.stringify({ measuredKb: measured, budgetKb: BUDGET_KB }, null, 2));
} else {
  console.log('JS bundle size (gzip)');
  for (const [name, detail, kb, budget] of rows) {
    const status = budget === null ? '' : kb <= budget ? `  ok   (budget ${budget} kB)` : `  OVER (budget ${budget} kB)`;
    console.log(`  ${name.padEnd(12)} ${kb.toFixed(1).padStart(7)} kB${status}   ${detail}`);
  }
  console.log('\n  initial chunks:');
  for (const file of initialFiles.sort((a, b) => gzipKb(b) - gzipKb(a))) {
    console.log(`    ${gzipKb(file).toFixed(1).padStart(7)} kB  ${file}`);
  }
}

const over = Object.entries(measured).filter(([name, kb]) => kb > BUDGET_KB[name]);
if (over.length > 0) {
  console.error(`\nBundle budget exceeded: ${over.map(([name, kb]) => `${name} ${kb.toFixed(1)} kB > ${BUDGET_KB[name]} kB`).join(', ')}.`);
  console.error('Trim the bundle (lazy-load the new code?) or raise BUDGET_KB in scripts/check-bundle-size.mjs on purpose.');
  process.exit(1);
}
