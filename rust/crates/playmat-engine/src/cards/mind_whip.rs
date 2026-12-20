//! Mind Whip: "Enchant creature. At the beginning of the upkeep of enchanted creature's controller, that player
//! may pay {3}. If they don't, Mind Whip deals 2 damage to that player and you tap that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MindWhip.MindWhipEffect", apply)];

/// Deals 2 damage to the enchanted creature's controller and taps the enchanted creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0).or(game.active) else { return Some(()) };
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some((enchanted, _)) = game.obj(src).attached_to else { return Some(()) };
    if game.obj(enchanted).zone != Zone::Battlefield {
        return Some(());
    }
    deal_damage(game, src, Target::Player(p), 2, false);
    if game.obj(enchanted).zone == Zone::Battlefield {
        tap(game, enchanted);
    }
    Some(())
}
