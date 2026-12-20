//! Donna Noble: "Soulbond. Whenever Donna Noble or a creature it's paired with is dealt damage, Donna Noble deals
//! that much damage to target opponent. Doctor's companion."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "DonnaNoble.DonnaNobleTriggeredAbility",
    "new DealtDamageAnyTriggeredAbility(new DamageTargetEffect(SavedDamageValue.MUCH), StaticFilters.FILTER_PERMANENT, SetTargetPointer.PERMANENT, false)",
    self_or_paired,
)];

/// `checkTrigger` only (no intervening-if recheck on resolution): the damaged permanent is Donna Noble itself or the
/// creature mutually paired with it via soulbond.
fn self_or_paired(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let Some(&Target::Obj(damaged)) = t.targets.first().and_then(|ts| ts.first()) else {
        return false;
    };
    if damaged == t.card {
        return true;
    }
    let donna = game.obj(t.card);
    donna.paired_with.is_some_and(|(other, oz)| {
        other == damaged && {
            let po = game.obj(other);
            po.zcc == oz && po.paired_with == Some((t.card, donna.zcc))
        }
    })
}
