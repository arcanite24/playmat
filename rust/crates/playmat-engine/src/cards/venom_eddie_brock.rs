//! Venom, Eddie Brock: "Menace. Whenever another creature dies, put a +1/+1 counter on Venom. If that creature
//! was a Villain, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VenomEddieBrock.VenomEddieBrockEffect", apply)];

/// Draws a card if the dying creature was a Villain (using last known information).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((died, _)) = cx.item.died else {
        return Some(());
    };
    let is_villain = match game.watch.left_battlefield.iter().rev().find(|l| l.id == died) {
        Some(l) => l.subtypes.iter().any(|s| s == "Villain") || game.obj(died).def.all_creature_types,
        None => game.has_subtype(died, "Villain"),
    };
    if is_villain {
        draw(game, cx.controller(), 1);
    }
    Some(())
}
