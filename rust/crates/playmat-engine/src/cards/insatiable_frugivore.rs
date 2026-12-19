//! Insatiable Frugivore: "When this creature enters, create a Food token, then you may exile three cards from your
//! graveyard. If you do, repeat this process."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("InsatiableFrugivore.InsatiableFrugivoreEffect", apply).tokens(&["FoodToken"])];

/// Creates a Food token, then repeatedly lets the controller exile three cards from their graveyard to create another.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let ctrl = cx.controller();
    let rule = item_rule(game, cx.item);
    loop {
        cx.create_tokens(game, d, &cx.tokens[0], 1);
        let gy = game.player(ctrl).graveyard.clone();
        if gy.len() < 3 {
            break;
        }
        if !choose_use(game, d, ctrl, "Exile three cards from your graveyard?")? {
            break;
        }
        let chosen = choose_cards_with(game, d, ctrl, &gy, &gy, 3, 3, &rule, true)?;
        if chosen.len() < 3 {
            break;
        }
        for c in chosen {
            if game.obj(c).zone == Zone::Graveyard {
                game.move_to(c, Zone::Exile);
            }
        }
    }
    Some(())
}
