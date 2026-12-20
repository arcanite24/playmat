//! Wasitora, Nekoru Queen: "Whenever Wasitora deals combat damage to a player, that player sacrifices a creature of
//! their choice. If the player can't, you create a 3/3 black, red, and green Cat Dragon creature token with flying."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("WasitoraNekoruQueen.WasitoraNekoruQueenEffect", apply).tokens(&["WasitoraCatDragonToken"]),
];

/// Has the damaged player sacrifice a creature of their choice; if they can't (or the sacrifice is prevented), creates
/// a 3/3 black, red, and green Cat Dragon creature token with flying for the controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(damaged_player) = cx.player(0) else { return Some(()) };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == damaged_player && game.has_type(p, CardType::Creature))
        .collect();
    let mut sacrificed = false;
    if !creatures.is_empty() {
        let rule = item_rule(game, cx.item);
        let chosen = choose_cards(game, d, damaged_player, &creatures, &creatures, 1, 1, &rule)?;
        if let Some(&c) = chosen.first() {
            if game.obj(c).zone == Zone::Battlefield {
                sacrifice(game, c);
                sacrificed = game.obj(c).zone != Zone::Battlefield;
            }
        }
    }
    if !sacrificed {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, 1);
        }
    }
    Some(())
}
