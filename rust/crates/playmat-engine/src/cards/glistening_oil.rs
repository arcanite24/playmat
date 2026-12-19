//! Glistening Oil: "Enchant creature. Enchanted creature has infect. At the beginning of your upkeep, put a -1/-1
//! counter on enchanted creature. When Glistening Oil is put into a graveyard from the battlefield, return
//! Glistening Oil to its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GlisteningOil.GlisteningOilEffect", apply)];

/// Puts a -1/-1 counter on the creature this Aura is attached to.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if game.obj(src).zone != Zone::Battlefield {
        return Some(());
    }
    if let Some(creature) = game.attached(src) {
        if game.obj(creature).zone == Zone::Battlefield {
            add_counters_by(game, creature, "-1/-1", 1, Some(cx.controller()));
        }
    }
    Some(())
}
