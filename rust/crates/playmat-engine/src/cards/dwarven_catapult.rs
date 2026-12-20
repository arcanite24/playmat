//! Dwarven Catapult: "Dwarven Catapult deals X damage divided evenly, rounded down, among all creatures target
//! opponent controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DwarvenCatapult.DwarvenCatapultEffect", apply)];

/// Deals floor(X / N) damage from the spell to each creature the target opponent controls, where N is the count of
/// creatures they control.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == opp && game.has_type(id, CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let amount = cx.item.x / creatures.len() as i32;
    if amount > 0 {
        for c in creatures {
            deal_damage(game, cx.source_id(), Target::Obj(c), amount, false);
        }
    }
    Some(())
}
