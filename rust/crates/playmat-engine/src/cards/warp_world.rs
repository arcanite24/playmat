//! Warp World: "Each player shuffles all permanents they own into their library, then reveals that many cards from
//! the top of their library. Each player puts all artifact, creature, and land cards revealed this way onto the
//! battlefield, then does the same for enchantment cards, then puts all cards revealed this way that weren't put onto
//! the battlefield on the bottom of their library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WarpWorld.WarpWorldEffect", apply)];

/// Shuffles all owned permanents into their owners' libraries, reveals that many cards from each library, puts
/// revealed artifacts/creatures/lands onto the battlefield, then enchantments, then puts the rest on the bottom of
/// their libraries in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let seats = game.seats();
    let mut owned_by: Vec<Vec<ObjId>> = vec![Vec::new(); seats];
    for perm in game.battlefield.iter().copied() {
        if !game.obj(perm).phased_out {
            owned_by[game.obj(perm).owner].push(perm);
        }
    }

    let mut counts: Vec<usize> = vec![0; seats];
    for offset in 0..seats {
        let p = (you + offset) % seats;
        let owned = std::mem::take(&mut owned_by[p]);
        let count = owned.len();
        for perm in owned {
            if game.obj(perm).zone == Zone::Battlefield {
                to_library(game, perm, true);
            }
        }
        if count > 0 {
            shuffle_library(game, p);
        }
        counts[p] = count;
    }

    // Matches Java's `game.processAction()` so permanents that left don't trigger from later moves.
    state_based_actions(game);

    let zcc = game.obj(src).zcc;
    let mut revealed_by: Vec<Vec<ObjId>> = vec![Vec::new(); seats];
    for offset in 0..seats {
        let p = (you + offset) % seats;
        let top: Vec<ObjId> = game.player(p).library.iter().take(counts[p]).copied().collect();
        if !top.is_empty() {
            game.revealed.push(crate::state::Revealed {
                source: src,
                zcc,
                paren: false,
                cards: top.iter().map(|&c| (c, Zone::Library)).collect(),
            });
        }
        revealed_by[p] = top;
    }

    state_based_actions(game);

    // Put artifacts, creatures, and lands onto the battlefield.
    for offset in 0..seats {
        let p = (you + offset) % seats;
        let mut to_bf = Vec::new();
        let mut rest = Vec::new();
        for c in std::mem::take(&mut revealed_by[p]) {
            let is_acl = {
                let o = game.obj(c);
                o.zone == Zone::Library
                    && (o.is(CardType::Artifact) || o.is(CardType::Creature) || o.is(CardType::Land))
            };
            if is_acl {
                to_bf.push(c);
            } else {
                rest.push(c);
            }
        }
        revealed_by[p] = rest;
        if !to_bf.is_empty() {
            enter_together(game, d, &to_bf)?;
        }
    }

    state_based_actions(game);

    // Put enchantments onto the battlefield.
    for offset in 0..seats {
        let p = (you + offset) % seats;
        let mut to_bf = Vec::new();
        let mut rest = Vec::new();
        for c in std::mem::take(&mut revealed_by[p]) {
            let is_ench = {
                let o = game.obj(c);
                o.zone == Zone::Library && o.is(CardType::Enchantment)
            };
            if is_ench {
                to_bf.push(c);
            } else {
                rest.push(c);
            }
        }
        revealed_by[p] = rest;
        if !to_bf.is_empty() {
            enter_together(game, d, &to_bf)?;
        }
    }

    // Put remaining revealed cards on the bottom of their owners' libraries in random order.
    for offset in 0..seats {
        let p = (you + offset) % seats;
        let rest: Vec<ObjId> = revealed_by[p].iter().copied().filter(|&c| game.obj(c).zone == Zone::Library).collect();
        if !rest.is_empty() && !put_on_library(game, d, p, &rest, false, false) {
            return None;
        }
    }

    Some(())
}

fn enter_together(game: &mut Game, d: &mut dyn Decider, cards: &[ObjId]) -> Option<()> {
    game.entering_together = cards.to_vec();
    let pending_before = game.pending.len();
    for &c in cards {
        if game.obj(c).zone != Zone::Library {
            continue;
        }
        let owner = game.obj(c).owner;
        if game.has_subtype(c, "Aura") {
            let fits_objs: Vec<ObjId> = game
                .battlefield
                .iter()
                .copied()
                .filter(|&p| {
                    !game.obj(p).phased_out && !game.protected_from(p, c) && can_attach_aura(game, owner, c, p)
                })
                .collect();
            let fits_players: Vec<Seat> = game
                .obj(c)
                .def
                .spell
                .targets
                .iter()
                .flat_map(|t| possible_targets(game, owner, t, Some(c)).0)
                .collect();
            if fits_objs.is_empty() && fits_players.is_empty() {
                // Rule 303.4g: an Aura that cannot legally attach stays in its current zone (library).
                continue;
            }
            if !fits_objs.is_empty() {
                let Some(&to) = choose_cards(game, d, owner, &fits_objs, &fits_objs, 1, 1, "")?.first() else {
                    continue;
                };
                let to_zcc = game.obj(to).zcc;
                game.attach_entering = Some((c, to, to_zcc));
                enter_battlefield(game, d, c, owner, false);
                if game.attach_entering.is_some_and(|(a, _, _)| a == c) {
                    game.attach_entering = None;
                }
            } else {
                let to_player = if fits_players.len() == 1 {
                    fits_players[0]
                } else {
                    loop {
                        match ask(
                            game,
                            d,
                            owner,
                            &Query::Target { players: fits_players.clone(), objs: Vec::new(), required: true },
                        ) {
                            Answer::Player(p) if fits_players.contains(&p) => break p,
                            Answer::Stop => {
                                game.entering_together.clear();
                                return None;
                            }
                            _ => {}
                        }
                    }
                };
                enter_battlefield(game, d, c, owner, false);
                if game.obj(c).zone == Zone::Battlefield {
                    game.attach_to_player(c, to_player);
                }
            }
        } else {
            enter_battlefield(game, d, c, owner, false);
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
    if d.stopped() {
        return None;
    }
    Some(())
}

fn can_attach_aura(game: &Game, you: Seat, card: ObjId, to: ObjId) -> bool {
    if !game.obj(card).is(CardType::Enchantment) {
        return false;
    }
    game.obj(card).def.spell.targets.iter().any(|t| match t {
        TargetDef::TargetPermanent { filter, .. } => game.filter_matches(filter, you, Some(card), to),
        t => possible_targets(game, you, t, Some(card)).1.contains(&to),
    })
}
