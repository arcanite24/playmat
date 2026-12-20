//! Sunken Hope: "At the beginning of each player's upkeep, that player returns a creature they control to its
//! owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SunkenHope.SunkenHopeReturnToHandEffect", apply)];

/// The active player chooses a creature they control (if any) and returns it to its owner's hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else {
        return Some(());
    };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == player && game.has_type(p, CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, player, &creatures, &creatures, 1, 1, &rule)?;
    if let Some(&target) = chosen.first() {
        if game.obj(target).zone == Zone::Battlefield {
            game.move_to(target, Zone::Hand);
        }
    }
    Some(())
}
