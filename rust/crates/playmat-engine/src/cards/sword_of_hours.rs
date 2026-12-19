//! Sword of Hours: "Whenever equipped creature deals combat damage, roll a d12. If the result is greater than the
//! damage dealt or the result is 12, double the number of +1/+1 counters on that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SwordOfHours.SwordOfHoursEffect", apply)];

/// Rolls a d12; if the roll is 12 or strictly greater than the combat damage dealt, doubles the +1/+1 counters on
/// the equipped creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let result = roll_die(game, you, 12, src);
    let damage = cx.item.x;
    if result != 12 && damage >= result {
        return Some(());
    }
    let attached = game.attached(src).or_else(|| game.obj(src).lki_attached_to.map(|(id, _)| id));
    let Some(perm) = attached else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let existing = game.obj(perm).counter("+1/+1");
    if existing > 0 {
        put_counters(game, perm, "+1/+1", existing, you);
    }
    Some(())
}
