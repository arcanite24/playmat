//! Baki's Curse: "Baki's Curse deals 2 damage to each creature for each Aura attached to that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BakisCurse.BakisCurseEffect", apply)];

/// Deals 2 damage to each creature on the battlefield for each Aura currently attached to it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let source = cx.source_id();
    let creatures: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|&id| game.has_type(id, CardType::Creature)).collect();
    for creature in creatures {
        let count = game.attachments(creature).filter(|&a| game.has_subtype(a, "Aura")).count() as i32;
        if count > 0 {
            deal_damage(game, source, Target::Obj(creature), count * 2, false);
        }
    }
    Some(())
}
