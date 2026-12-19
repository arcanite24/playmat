//! Heartless Conscription: "Exile all creatures. For each card exiled this way, you may play that card for as long as
//! it remains exiled, and mana of any type can be spent to cast that spell. Exile Heartless Conscription."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HeartlessConscription.HeartlessConscriptionEffect", apply)];

/// Exiles all active creatures; for each card exiled this way, allows the controller to play it while it remains
/// exiled and spend mana of any type to cast it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| !game.obj(*id).phased_out && game.has_type(*id, CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    for id in &creatures {
        if game.obj(*id).zone == Zone::Battlefield {
            game.move_to(*id, Zone::Exile);
        }
    }
    for id in creatures {
        if game.obj(id).zone == Zone::Exile && !game.obj(id).token {
            let o = game.obj_mut(id);
            o.may_play = Some((controller, u32::MAX));
            o.any_mana = true;
        }
    }
    Some(())
}
