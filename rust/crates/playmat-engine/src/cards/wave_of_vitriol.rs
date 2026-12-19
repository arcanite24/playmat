//! Wave of Vitriol: "Each player sacrifices all artifacts, enchantments, and nonbasic lands they control. For each
//! land sacrificed this way, its controller may search their library for a basic land card and put it onto the
//! battlefield tapped. Then each player who searched their library this way shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WaveOfVitriol.WaveOfVitriolEffect", apply)];

fn players_in_range(game: &Game, you: Seat) -> Vec<Seat> {
    let n = game.seats();
    (0..n).map(|i| (you + i) % n).filter(|&p| !game.player(p).lost).collect()
}

/// Each player sacrifices all artifacts, enchantments, and nonbasic lands they control; for each land sacrificed
/// this way, its controller may search for up to that many basic lands and put them onto the battlefield tapped,
/// then shuffle.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let players = players_in_range(game, you);
    let mut sacrificed_lands: Vec<(Seat, usize)> = Vec::new();
    for p in players {
        let to_sac: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| {
                game.obj(o).controller == p
                    && (game.has_type(o, CardType::Artifact)
                        || game.has_type(o, CardType::Enchantment)
                        || (game.has_type(o, CardType::Land) && !game.has_supertype(o, "BASIC")))
            })
            .collect();
        let mut land_count = 0;
        for perm in to_sac {
            if game.obj(perm).zone != Zone::Battlefield {
                continue;
            }
            let was_land = game.has_type(perm, CardType::Land);
            let zcc = game.obj(perm).zcc;
            sacrifice(game, perm);
            if was_land && (game.obj(perm).zone != Zone::Battlefield || game.obj(perm).zcc != zcc) {
                land_count += 1;
            }
        }
        if land_count > 0 {
            sacrificed_lands.push((p, land_count));
        }
    }

    let mut to_battlefield: Vec<(ObjId, Seat)> = Vec::new();
    let mut to_shuffle: Vec<Seat> = Vec::new();
    for (p, count) in sacrificed_lands {
        let msg = format!("Search your library for up to {count} basic lands?");
        if !choose_use(game, d, p, &msg)? {
            continue;
        }
        let basics: Vec<ObjId> = game
            .player(p)
            .library
            .iter()
            .copied()
            .filter(|&c| game.has_type(c, CardType::Land) && game.has_supertype(c, "BASIC"))
            .collect();
        let chosen = choose_cards_rounds(game, d, p, &basics, 0, count)?;
        if !chosen.is_empty() {
            for c in chosen {
                to_battlefield.push((c, p));
            }
            to_shuffle.push(p);
        }
    }

    if !to_battlefield.is_empty() {
        let cards: Vec<ObjId> = to_battlefield.iter().map(|&(c, _)| c).collect();
        game.entering_together = cards.clone();
        let pending_before = game.pending.len();
        for &(c, owner) in &to_battlefield {
            if game.obj(c).zone == Zone::Library {
                enter_battlefield(game, d, c, owner, false);
                if game.obj(c).zone == Zone::Battlefield {
                    game.obj_mut(c).tapped = true;
                }
                if d.stopped() {
                    game.entering_together.clear();
                    return None;
                }
            }
        }
        game.entering_together.clear();
        if game.pending.len() > pending_before + 1 {
            let mut fired = game.pending.split_off(pending_before);
            let key = |g: &Game, t: &StackItem| {
                let event = t.entering.unwrap_or(t.card);
                let at = cards.iter().position(|c| *c == event).unwrap_or(cards.len());
                (at, g.trigger_key(t))
            };
            fired.sort_by_key(|t| key(game, t));
            game.pending.extend(fired);
        }
    }

    for p in to_shuffle {
        let mut library = std::mem::take(&mut game.player_mut(p).library);
        game.rng.shuffle(&mut library);
        game.player_mut(p).library = library;
    }
    Some(())
}
