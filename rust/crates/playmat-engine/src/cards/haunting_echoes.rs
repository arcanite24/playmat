//! Haunting Echoes: "Exile all cards from target player's graveyard other than basic land cards. For each card exiled
//! this way, search that player's library for all cards with the same name as that card and exile them. Then that
//! player shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HauntingEchoes.HauntingEchoesEffect", apply)];

/// Exiles non-(basic land) cards from the target player's graveyard, searches their library for cards with the same
/// names and exiles them, then shuffles that player's library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let graveyard = game.player(target_player).graveyard.clone();
    let to_exile: Vec<ObjId> = graveyard
        .into_iter()
        .filter(|c| !(game.has_supertype(*c, "BASIC") && game.has_type(*c, CardType::Land)))
        .collect();
    let mut exiled = Vec::new();
    for c in to_exile {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            exiled.push(c);
        }
    }
    let names: Vec<String> = exiled
        .iter()
        .map(|c| game.obj(*c).name().to_string())
        .filter(|n| !n.is_empty())
        .collect();
    let source = cx.source_id();
    if !cards::cant_search_library(game, controller, target_player, source) {
        let mut library = game.player(target_player).library.clone();
        if let Some(n) = cards::search_limit(game, controller, target_player) {
            library.truncate(n);
        }
        let mut shown = library.clone();
        shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
        let possible: Vec<ObjId> = library
            .into_iter()
            .filter(|c| {
                let name = game.obj(*c).name();
                !name.is_empty() && names.iter().any(|n| n == name)
            })
            .collect();
        game.searching = Some((shown, Vec::new()));
        let mut chosen: Vec<ObjId> = Vec::new();
        let mut complete = false;
        while !complete {
            let left: Vec<ObjId> = possible.iter().copied().filter(|c| !chosen.contains(c)).collect();
            if let Some((_, so_far)) = &mut game.searching {
                so_far.clone_from(&chosen);
            }
            match ask(game, d, controller, &Query::Cards { objs: left.clone(), required: false }) {
                Answer::Obj(o) if chosen.contains(&o) => chosen.retain(|c| *c != o),
                Answer::Obj(o) if left.contains(&o) => {
                    chosen.push(o);
                    if possible.iter().all(|c| chosen.contains(c)) {
                        complete = true;
                    }
                }
                Answer::Stop => {
                    game.searching = None;
                    return None;
                }
                Answer::Bool(_) => break,
                _ => {}
            }
            if d.stopped() {
                game.searching = None;
                return None;
            }
        }
        game.searching = None;
        let sources = game.trigger_sources();
        let fired = game.triggers(sources, |_, _, you, t| {
            matches!(t, Trigger::OpponentSearchesLibrary) && you != controller
        });
        game.pending.extend(fired);
        for c in chosen {
            game.move_to(c, Zone::Exile);
        }
    }
    let mut lib = game.player(target_player).library.clone();
    game.rng.shuffle(&mut lib);
    game.player_mut(target_player).library = lib;
    Some(())
}
