//! Mana Breach: "Whenever a player casts a spell, that player returns a land they control to its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ManaBreach.ManaBreachEffect", apply)];

/// The targeted player chooses a land they control and returns it to its owner's hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == player && game.has_type(o, CardType::Land))
        .collect();
    if lands.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, player, &lands, &lands, 1, 1, &rule)?;
    if let Some(&land) = chosen.first() {
        if game.obj(land).zone == Zone::Battlefield {
            game.move_to(land, Zone::Hand);
        }
    }
    Some(())
}
