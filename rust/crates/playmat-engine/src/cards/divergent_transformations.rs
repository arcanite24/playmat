//! Divergent Transformations: "Exile two target creatures. For each of those creatures, its controller reveals cards
//! from the top of their library until they reveal a creature card, puts that card onto the battlefield, then
//! shuffles the rest into their library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DivergentTransformations.DivergentTransformationsEffect", apply)];

/// Exiles the target creatures, then for each exiled creature's controller in target order, reveals from the top of
/// their library until a creature card is found, reveals and puts it onto the battlefield under their control, and
/// shuffles the library if any other cards were revealed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut controllers: Vec<Seat> = Vec::new();
    let mut to_exile: Vec<ObjId> = Vec::new();
    for target in cx.objs(0) {
        if game.obj(target).zone == Zone::Battlefield {
            controllers.push(game.obj(target).controller);
            to_exile.push(target);
        }
    }
    for perm in to_exile {
        game.move_to(perm, Zone::Exile);
    }
    let zcc = game.obj(cx.source_id()).zcc;
    for player in controllers {
        let library = game.player(player).library.clone();
        if library.is_empty() {
            continue;
        }
        let mut revealed: Vec<ObjId> = Vec::new();
        let mut found: Option<ObjId> = None;
        for c in library {
            revealed.push(c);
            if game.obj(c).is(CardType::Creature) {
                found = Some(c);
                break;
            }
        }
        if let Some(creature) = found {
            let cards = revealed.iter().map(|&c| (c, Zone::Library)).collect();
            game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards });
            if !put_cards(game, d, player, &[creature], crate::card::PutCards::Battlefield) {
                return None;
            }
            revealed.retain(|&c| c != creature);
        }
        if !revealed.is_empty() {
            let mut lib = game.player(player).library.clone();
            game.rng.shuffle(&mut lib);
            game.player_mut(player).library = lib;
        }
    }
    Some(())
}
