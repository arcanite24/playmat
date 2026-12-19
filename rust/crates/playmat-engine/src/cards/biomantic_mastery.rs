//! Biomantic Mastery: "Draw a card for each creature target player controls, then draw a card for each creature
//! another target player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BiomanticMastery.BiomanticMasteryEffect", apply)];

/// For each targeted player in order, the controller draws a card for each creature that player controls.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(targets) = cx.legal.first() else { return Some(()) };
    for t in targets {
        let Target::Player(player) = *t else { continue };
        if game.player(player).lost {
            continue;
        }
        let creatures = game
            .battlefield
            .iter()
            .filter(|&&id| game.obj(id).controller == player && game.has_type(id, CardType::Creature))
            .count();
        if creatures > 0 {
            draw(game, you, creatures);
        }
    }
    Some(())
}
