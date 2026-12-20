//! Hurkyl's Recall: "Return all artifacts target player owns to their hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HurkylsRecall.HurkylsRecallReturnToHandEffect", apply)];

/// Returns every artifact permanent owned by the targeted player to its owner's hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(owner) = cx.player(0) else { return Some(()) };
    let to_return: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.has_type(o, crate::card::CardType::Artifact) && game.obj(o).owner == owner)
        .collect();
    for o in to_return {
        if game.obj(o).zone == Zone::Battlefield {
            game.move_to(o, Zone::Hand);
        }
    }
    Some(())
}
