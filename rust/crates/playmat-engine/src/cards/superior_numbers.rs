//! Superior Numbers: "Superior Numbers deals damage to target creature equal to the number of creatures you control
//! in excess of the number of creatures target opponent controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SuperiorNumbers.SuperiorNumbersEffect", apply)];

/// Deals damage to the target creature equal to the excess of creatures controlled by you over creatures controlled by
/// the target opponent.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    let Some(opponent) = cx.player(1) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let count_creatures = |seat: Seat| {
        game.battlefield
            .iter()
            .filter(|&&p| {
                let o = game.obj(p);
                !o.phased_out && o.controller == seat && game.has_type(p, CardType::Creature)
            })
            .count() as i32
    };
    let damage = (count_creatures(you) - count_creatures(opponent)).max(0);
    if damage > 0 {
        deal_damage(game, cx.source_id(), Target::Obj(creature), damage, false);
    }
    Some(())
}
