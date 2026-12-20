//! Split the Party: "Choose target player. Return half the creatures they control to their owner's hand, rounded up."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SplitTheParty.SplitThePartyEffect", apply)];

/// Chooses half the creatures controlled by the target player, rounded up, and returns them to their owners' hands.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| game.obj(*o).controller == target_player && game.has_type(*o, CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let half = (creatures.len() / 2) + (creatures.len() % 2);
    let rule = format!("creatures controlled by {}", log::player(target_player));
    let chosen = choose_cards(game, d, you, &creatures, &creatures, half, half, &rule)?;
    for c in chosen {
        if game.obj(c).zone == Zone::Battlefield {
            game.move_to(c, Zone::Hand);
        }
    }
    Some(())
}
