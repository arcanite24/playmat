---
title: Card Treatments, Living Boards, and Match Controls
date: 2026-12-16
tag: Feature Update
version: Dec 2026
summary: 19 WebGL2 card finishes, 8 layout treatments, living board motion, Cancel and Undo across selection prompts, turn recaps, controlled-turn fixes, and a single-container Docker image.
hero: images/2026-12-atelier/atraxa-diorama.webp
hero_alt: Atraxa, Praetors' Voice rendered in Playmat Atelier's Layered Diorama treatment
hero_fit: contain
---

<section class="bento" aria-label="December 2026 update highlights">
  <div class="bento-tile span-7 tall bento-tile--stage">
    <h3>WebGL2 finishes and layered dioramas</h3>
    <p>Cards can now carry real surface finishes rendered with WebGL2 depth and normal-map shaders in inspect views, backed by lightweight CSS overlays across the battlefield and hand. Every finish respects the shared table light so tilted cards catch the same highlight.</p>
    <div class="bento-duo">
      <figure class="bento-card-art">
        <img src="images/2026-12-atelier/atraxa-diorama.webp" alt="Atraxa, Praetors' Voice in a gilded Layered Diorama frame with stained-glass depth layers">
        <figcaption>Layered Diorama · Atraxa</figcaption>
      </figure>
      <figure class="bento-card-art">
        <img src="images/2026-12-atelier/rhystic-study.webp" alt="Rhystic Study in the Astral Study showcase card treatment">
        <figcaption>Astral Study · Rhystic Study</figcaption>
      </figure>
    </div>
    <div class="bento-nums">
      <div class="bento-num">
        <strong>19</strong>
        <span>PBR surface finishes</span>
      </div>
      <div class="bento-num">
        <strong>8</strong>
        <span>Layout treatments</span>
      </div>
      <div class="bento-num bento-num--sage">
        <strong>3</strong>
        <span>Motion settings</span>
      </div>
    </div>
  </div>

  <div class="bento-tile span-5 bento-tile--stitched">
    <h3>One card, ten atelier themes</h3>
    <p>From stained cathedral glass and Art Deco gilding to Kaladesh filigree, cyber neon, and storybook ink, the new offline art pipeline bakes aligned foil masks and FX layers per theme.</p>
    <div class="bento-fan" aria-label="Five Lightning Bolt custom treatment themes">
      <figure><img src="images/2026-12-atelier/bolt-cathedral.webp" alt="Lightning Bolt in Stained Cathedral theme"></figure>
      <figure><img src="images/2026-12-atelier/bolt-deco.webp" alt="Lightning Bolt in Art Deco Gilded theme"></figure>
      <figure><img src="images/2026-12-atelier/bolt-cyber.webp" alt="Lightning Bolt in Neon Cyber theme"></figure>
      <figure><img src="images/2026-12-atelier/bolt-invention.webp" alt="Lightning Bolt in Kaladesh Invention theme"></figure>
      <figure><img src="images/2026-12-atelier/bolt-fable.webp" alt="Lightning Bolt in Storybook Fable theme"></figure>
    </div>
  </div>

  <div class="bento-tile span-5">
    <h3>Living board motion</h3>
    <p>Permanents on the table now pick up gentle staggered 3D micro-sway, pointer tilt, lifted hand tilt, and stack or enter-the-battlefield light sweeps. Open any layered card in inspect view to explode its foreground, midground, and frame planes in 3D.</p>
    <ul class="bento-pills" aria-label="Sample card finishes">
      <li>Foil</li>
      <li>Etched</li>
      <li>Gilded</li>
      <li>Surge</li>
      <li>Galaxy</li>
      <li>Lenticular</li>
      <li>Shattered</li>
      <li>Oilslick</li>
      <li>Coldfoil</li>
      <li>Goldleaf</li>
      <li>Prismatic</li>
      <li>Halftone</li>
    </ul>
  </div>

  <div class="bento-tile span-6">
    <h3>Cancel and Undo across every prompt</h3>
    <p>Misclicks during casting and combat are much easier to take back. You can now cancel X announcements, target picking, blocker assignments, multi-amount splits, and OrCost prompts, and undo mana taps even while spells are on the stack.</p>
    <div class="bento-keys" aria-label="Turn skip and priority controls">
      <span><kbd>F3</kbd> Cancel active skip</span>
      <span><kbd>F4</kbd> Toggle pass to end</span>
      <span><kbd>F9</kbd> Toggle pass turn</span>
      <span><kbd>Full Control</kbd> Clears active skips</span>
    </div>
  </div>

  <div class="bento-tile span-6 bento-tile--sage">
    <h3>Turn recaps, controlled turns, and match flow</h3>
    <ul class="bento-list">
      <li><strong>What happened recap:</strong> collapsible turn summaries and a cards-involved strip inside the GameLog, plus an animated die-roll banner.</li>
      <li><strong>Controlled opponent turns:</strong> Mindslaver and The Dominion Bracelet no longer auto-pass priority, display the controlled hand throughout the turn, and add a one-click hand toggle.</li>
      <li><strong>Decks and ranked:</strong> favorite decks shelf, 40-life Commander duels in Matchup Lab, higher-contrast playable highlights, and ranked resume or concede.</li>
    </ul>
  </div>

  <div class="bento-tile span-12 bento-tile--stitched">
    <div class="bento-split bento-split--media-left">
      <div class="bento-cabinet-feature">
        <img src="images/2026-12-atelier/tabletop-atelier.webp" alt="Tabletop Atelier capsule machine cabinet">
      </div>
      <div class="bento-copy">
        <h3>Single-container Docker image, Unraid, and Legacy Archive</h3>
        <p>Self-hosters can now deploy Playmat as a single all-in-one Docker container or straight from the new Unraid Community Applications template. In Career mode, capsule Waves 1 through 5 move into the Legacy Archive vault (still pullable anytime) to make room for Atelier Press treatments.</p>
        <p><a href="../docs/server.html">Read the server guide</a> · <a href="../docs/capsules.html">Capsule machine docs</a> · <a href="https://github.com/arcanite24/playmat/pull/615">PR #615</a></p>
      </div>
    </div>
  </div>
</section>

## Tuning visual effects in Settings

Not everyone wants animated foil shimmer on every permanent, especially on battery or when running reduced motion. Look for **Card style effects** in Settings to pick your preferred level:

| Setting | Battlefield & hand | Card inspect / zoom |
| --- | --- | --- |
| **Fancy** | Synchronized table lighting, gentle idle 3D micro-sway, pointer tilt, and ETB light sweeps | Full WebGL2 PBR shader and 3D exploded layer preview |
| **Subtle** | Restrained highlights with calmer tilt response | Full WebGL2 inspection on demand |
| **Still** | Static artwork with no ambient motion | Flat artwork with printed-card toggle |

If your operating system has **Reduce Motion** enabled, Playmat automatically drops ambient sway and sweeps.

![Command Tower rendered in the Layered Diorama treatment](images/2026-12-atelier/command-tower.webp "Command Tower baked through the new Atelier framing and depth-layer pipeline.")

## Mid-game auto-answers and rules fixes

Alongside the UI work, patron feedback drove a round of rules and turn-control fixes ([PR #612](https://github.com/arcanite24/playmat/pull/612), [PR #621](https://github.com/arcanite24/playmat/pull/621), [PR #622](https://github.com/arcanite24/playmat/pull/622), and [PR #624](https://github.com/arcanite24/playmat/pull/624)):

- **Per-rule auto-answer controls:** an in-match pill in the action cluster lets you turn off a single auto-answer rule mid-game without wiping the rest.
- **Game log scroll lock:** scrolling up to read an earlier turn pauses auto-scroll and shows a **Jump to latest** button.
- **Non-primary hand abilities:** cycling and alternate hand abilities ask for confirmation instead of firing on an accidental click, and the client displays a running commit stamp in the footer and account menu.
- **Graveyard, Aura, and delayed-counter rules:** fixed Animate Dead targeting creatures with protection in the graveyard, Anger keeping haste after an opponent reanimates and kills it, and Summon: Fenrir's Chapter II counter no longer carrying over if the creature is countered or bounced.
- **Self-healing AI search pool:** wedged AI search threads now time out cleanly and recover instead of stalling a table ([PR #618](https://github.com/arcanite24/playmat/pull/618)).
