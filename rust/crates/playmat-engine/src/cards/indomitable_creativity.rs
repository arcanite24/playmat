//! Indomitable Creativity: "Destroy X target artifacts and/or creatures. For each permanent destroyed this way, its
//! controller reveals cards from the top of their library until an artifact or creature card is revealed and exiles
//! that card. Those players put the exiled cards onto the battlefield, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("IndomitableCreativity.IndomitableCreativityEffect", apply)];

/// Destroys each targeted artifact or creature (regeneration allowed). For each permanent actually destroyed, its
/// controller reveals cards from the top of their library until an artifact or creature card is revealed and exiles
/// it. Then each of those players puts their exiled cards onto the battlefield and shuffles their library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let targets = cx.objs(0);
    let mut destroyed: Vec<Seat> = Vec::new();
    for target in targets {
        if game.obj(target).zone != Zone::Battlefield {
            continue;
        }
        let controller = game.obj(target).controller;
        let old_zcc = game.obj(target).zcc;
        destroy_with(game, target, true);
        if game.obj(target).zone != Zone::Battlefield || game.obj(target).zcc != old_zcc {
            destroyed.push(controller);
        }
    }
    if destroyed.is_empty() {
        return Some(());
    }
    state_based_actions(game);
    let src = cx.source_id();
    let src_zcc = game.obj(src).zcc;
    let mut by_player: Vec<(Seat, Vec<ObjId>)> = Vec::new();
    for player in destroyed {
        if game.player(player).library.is_empty() {
            continue;
        }
        let entry = match by_player.iter_mut().find(|(p, _)| *p == player) {
            Some((_, cards)) => cards,
            None => {
                by_player.push((player, Vec::new()));
                &mut by_player.last_mut().unwrap().1
            }
        };
        let mut revealed: Vec<ObjId> = Vec::new();
        for c in game.player(player).library.clone() {
            revealed.push(c);
            if game.has_type(c, CardType::Artifact) || game.has_type(c, CardType::Creature) {
                game.move_to(c, Zone::Exile);
                if game.obj(c).zone == Zone::Exile {
                    entry.push(c);
                }
                break;
            }
        }
        let shown = revealed.iter().map(|c| (*c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc: src_zcc, paren: false, cards: shown });
    }
    state_based_actions(game);
    for (player, cards) in by_player {
        if !cards.is_empty() && !put_cards(game, d, player, &cards, crate::card::PutCards::Battlefield) {
            return None;
        }
        let mut library = game.player(player).library.clone();
        game.rng.shuffle(&mut library);
        game.player_mut(player).library = library;
    }
    Some(())
}
