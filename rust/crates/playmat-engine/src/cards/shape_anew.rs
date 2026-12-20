//! Shape Anew: "The controller of target artifact sacrifices it, then reveals cards from the top of their library
//! until they reveal an artifact card. That player puts that card onto the battlefield, then shuffles all other cards
//! revealed this way into their library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShapeAnew.ShapeAnewEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let target_controller = game.obj(target).controller;
    sacrifice(game, target);
    let mut revealed = Vec::new();
    let mut artifact = None;
    for c in game.player(target_controller).library.clone() {
        revealed.push(c);
        if game.has_type(c, CardType::Artifact) {
            artifact = Some(c);
            break;
        }
    }
    if !revealed.is_empty() {
        game.revealed.push(crate::state::Revealed {
            source: cx.source.0,
            zcc: cx.source.1,
            paren: false,
            cards: revealed.iter().map(|&c| (c, Zone::Library)).collect(),
        });
    }
    if let Some(card) = artifact {
        enter_battlefield(game, d, card, target_controller, false);
    }
    let mut library = std::mem::take(&mut game.player_mut(target_controller).library);
    game.rng.shuffle(&mut library);
    game.player_mut(target_controller).library = library;
    Some(())
}
