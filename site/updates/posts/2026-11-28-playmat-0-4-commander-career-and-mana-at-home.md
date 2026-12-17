---
title: Playmat 0.4.0: Commander Career, PvE Modes, and Mana@Home
date: 2026-11-28
tag: Release
version: v0.4.0
summary: Six 100-card Commander precons and Precon Upgrade League, expanded PvE modes (Spire Gauntlet, Hordes 2.0, Archenemy, Planechase, 2HG), 3D companions, Mana@Home distributed self-play, and public AI benchmarks.
hero: ../assets/screens/career.webp
hero_alt: Playmat Career mode hub with campaigns, leagues, and collection progression
hero_fit: cover
---

<section class="bento" aria-label="Playmat 0.4.0 highlights">
  <div class="bento-tile span-7 tall bento-tile--stage">
    <h3>Commander Career and Precon Upgrade League</h3>
    <p>Career mode expands to 100-card singleton. Pick a free Commander precon starter, build with format-aware singleton and color-identity checks, and climb a 5-tier Commander AI roster in both 1v1 duels and 4-player pods with multiplayer threat evaluation.</p>
    <figure class="bento-shot">
      <img src="../assets/screens/career.webp" alt="Playmat Career mode screen showing campaign paths, league play, and collection progress">
    </figure>
    <div class="bento-nums">
      <div class="bento-num">
        <strong>6</strong>
        <span>Commander starter precons</span>
      </div>
      <div class="bento-num">
        <strong>5 tiers</strong>
        <span>Commander AI roster</span>
      </div>
      <div class="bento-num bento-num--sage">
        <strong>1v1 &amp; 4P</strong>
        <span>Pod upgrade league</span>
      </div>
    </div>
  </div>

  <div class="bento-tile span-5 bento-tile--stitched">
    <h3>Four new cabinets and Coin Boutique</h3>
    <p>Four freshly painted capsule cabinets join the shop alongside a direct-purchase Coin Cosmetics Boutique with weekly rotating Curator's Picks at 20% off.</p>
    <div class="bento-shelf" aria-label="New capsule cabinets in Playmat 0.4.0">
      <figure>
        <img src="images/2026-11-v0-4-0/commander-vault.webp" alt="Commander's Vault capsule cabinet">
        <figcaption>Commander's Vault</figcaption>
      </figure>
      <figure>
        <img src="images/2026-11-v0-4-0/planar-horizons.webp" alt="Planar Horizons capsule cabinet">
        <figcaption>Planar Horizons</figcaption>
      </figure>
      <figure>
        <img src="images/2026-11-v0-4-0/legends-showcase.webp" alt="Legends Showcase capsule cabinet">
        <figcaption>Legends Showcase</figcaption>
      </figure>
    </div>
  </div>

  <div class="bento-tile span-5">
    <h3>Articulated 3D companions and Bond XP</h3>
    <p>Unlock three articulated 3D table companions (Clockwork Owl, Mini Dragon, and Golem Pup), level Bond XP tiers 1 through 5 for reactive table emotes and accessories, and equip 5 Command-Zone frames synced across browsers.</p>
    <div class="bento-shelf bento-shelf--companions" aria-label="Companion portraits">
      <figure>
        <img src="images/2026-11-v0-4-0/atelier-owl.webp" alt="Atelier Owl companion perched on brass calipers">
        <figcaption>Atelier Owl</figcaption>
      </figure>
      <figure>
        <img src="images/2026-11-v0-4-0/clockwork-scarab.webp" alt="Clockwork Scarab companion on a workbench">
        <figcaption>Clockwork Scarab</figcaption>
      </figure>
      <figure>
        <img src="images/2026-11-v0-4-0/astral-phoenix.webp" alt="Astral Phoenix companion glowing in violet starlight">
        <figcaption>Astral Phoenix</figcaption>
      </figure>
    </div>
  </div>

  <div class="bento-tile span-6 bento-tile--sage">
    <h3>Spire Gauntlet, Hordes 2.0, Archenemy, and 2HG</h3>
    <ul class="bento-list">
      <li><strong>Commanders of the Spire:</strong> 3-player Elite encounters, Card Cut at rest sites, Foil Forge upgrades, 15 relics, 20 bosses, 6 Act 3 final bosses, and 10 Commander bosses.</li>
      <li><strong>Hordes 2.0 &amp; Archenemy:</strong> 10 Hordes with BYOD, Commander scale, and Endless Waves; 24 Archenemy schemes with Hunt and Become 1v3.</li>
      <li><strong>Planechase, 2HG &amp; Campaigns:</strong> collapsible planar banner, Two-Headed Giant solo with a team-aware AI ally, 24 rotating weekly challenges, 2 story campaigns, and 10 new puzzles.</li>
    </ul>
  </div>

  <div class="bento-tile span-6">
    <h3>Mana@Home and public AI benchmarks</h3>
    <p>Lend spare CPU or GPU cycles to Playmat's distributed self-play swarm with Live Watch and cosmetics credits, and track every neural and search checkpoint on the public Archbench leaderboard.</p>
    <div class="bento-nums">
      <div class="bento-num">
        <strong>255k+</strong>
        <span>Self-play games logged</span>
      </div>
      <div class="bento-num">
        <strong>6.29M</strong>
        <span>Training decisions</span>
      </div>
      <div class="bento-num bento-num--sage">
        <strong>+120 Elo</strong>
        <span>Peak vs omniscient search</span>
      </div>
    </div>
    <p><a href="../benchmarks/">Open the AI leaderboard</a> · <a href="../docs/swarm.html">Join Mana@Home</a></p>
  </div>

  <div class="bento-tile span-12 bento-tile--stitched">
    <div class="bento-split">
      <div class="bento-copy">
        <h3>Rust engine progress and expanded Ranked tracks</h3>
        <p>AI Ranked and Leagues now cover Pauper, Brawl, Legacy, and Limited alongside Standard, Pioneer, and Modern, with archetype playbooks and seasonal rotation. Under the hood, the Rust port covers 14,224 verified Pioneer cards and all 304 platform RPCs.</p>
        <p><a href="../rust/">Read the Rust port tracker</a> · <a href="../docs/career.html">Career and solo docs</a></p>
      </div>
      <div class="bento-nums">
        <div class="bento-num">
          <strong>14,224</strong>
          <span>Verified Pioneer cards in Rust</span>
        </div>
        <div class="bento-num">
          <strong>304 / 304</strong>
          <span>Platform RPCs covered</span>
        </div>
        <div class="bento-num bento-num--sage">
          <strong>7 formats</strong>
          <span>AI Ranked &amp; League tracks</span>
        </div>
      </div>
    </div>
  </div>
</section>

## Downloads and desktop installers

Playmat 0.4.0 ships as a single self-contained installer for Windows, macOS, and Linux with Java bundled inside. Install it, launch Playmat, and play AI, Career, or LAN games with friends right in your browser.

- [Playmat 0.4.0 on GitHub Releases](https://github.com/arcanite24/playmat/releases/tag/v0.4.0)
- [Play online at playmat.deimos.studio](https://playmat.deimos.studio)
- [Self-host with Docker](../docs/server.html)

## Notable gameplay and multiplayer fixes

- **Server-synced looks:** cosmetics unlocks and equipped looks persist across browsers, and oversized avatar frames clip cleanly into circular discs.
- **Complete basic-land printing picker:** the printing picker loads every page so all basic land printings appear.
- **Mana and hybrid payments:** manual mana pool payments respect as-though spending effects, and colorless hybrid mana pays cleanly.
- **Turn flow and reconnects:** "Pass to end of turn" ends with its own turn instead of skipping the next one, optional trigger prompts clarify when the "may" choice happens, the game log keeps updating after reconnects, and multiplayer seats stay clockwise after rollbacks.
- **Setup polish:** added mulligan options, an AI pacing slider, clearer 4-player seats, and a full [Career guide](../docs/career.html) on the docs site.
