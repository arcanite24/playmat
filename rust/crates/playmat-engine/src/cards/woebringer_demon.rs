//! Woebringer Demon: "Flying. At the beginning of each player's upkeep, that player sacrifices a creature of their
//! choice. If the player can't, sacrifice Woebringer Demon."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WoebringerDemon.WoebringerDemonEffect", apply)];

/// The upkeep player chooses and sacrifices a creature they control; if they can't, sacrifices the source.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if let Some(current) = cx.player(0).or(game.active) {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| game.obj(o).controller == current && game.has_type(o, CardType::Creature))
            .collect();
        if !creatures.is_empty() {
            let rule = item_rule(game, cx.item);
            let chosen = choose_cards(game, d, current, &creatures, &creatures, 1, 1, &rule)?;
            if let Some(&c) = chosen.first() {
                sacrifice(game, c);
                return Some(());
            }
        }
    }
    if cx.source_on_battlefield(game) {
        sacrifice(game, cx.source_id());
    }
    Some(())
}
