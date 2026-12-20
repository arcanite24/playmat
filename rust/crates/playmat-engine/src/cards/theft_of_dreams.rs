//! Theft of Dreams: "Draw a card for each tapped creature target opponent controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheftOfDreams.TheftOfDreamsEffect", apply)];

/// Counts tapped creatures controlled by the targeted opponent and draws that many cards for the controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let count = game
        .battlefield
        .iter()
        .filter(|&&id| {
            let o = game.obj(id);
            o.controller == opp && o.tapped && game.has_type(id, CardType::Creature)
        })
        .count();
    if count > 0 {
        draw(game, cx.controller(), count);
    }
    Some(())
}
