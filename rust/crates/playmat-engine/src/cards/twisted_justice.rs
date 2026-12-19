//! Twisted Justice: "Target player sacrifices a creature. You draw cards equal to that creature's power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TwistedJustice.TwistedJusticeEffect", apply)];

/// The target player chooses and sacrifices a creature they control; the controller then draws cards equal to its
/// last power on the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else {
        return Some(());
    };
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            !game.obj(o).phased_out
                && game.obj(o).controller == target_player
                && game.has_type(o, CardType::Creature)
        })
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, target_player, &creatures, &creatures, 1, 1, &item_rule(game, cx.item))?;
    if let Some(&creature) = chosen.first() {
        let power = game.power_toughness(creature).0;
        sacrifice(game, creature);
        if power > 0 {
            draw(game, you, power as usize);
        }
    }
    Some(())
}
