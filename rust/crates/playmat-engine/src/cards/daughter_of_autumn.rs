//! Daughter of Autumn: "{W}: The next 1 damage that would be dealt to target white creature this turn is dealt to
//! Daughter of Autumn instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "DaughterOfAutumn.DaughterOfAutumnPreventDamageTargetEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)
.args(&["duration", "amount"])];

/// Damage to the targeted white creature while Daughter of Autumn is a creature on the battlefield and unused
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.kind != EventType::DamagePermanent || ev.amount <= 0 {
        return false;
    }
    let initial = cx.arg_int(1).unwrap_or(1);
    if cx.left(game, initial) <= 0 {
        return false;
    }
    let Some(t) = ev.target else { return false };
    cx.target_obj(game, 0) == Some(t)
        && game.obj(cx.source).zone == Zone::Battlefield
        && game.has_type(cx.source, CardType::Creature)
        && !ev.applied.contains(&cx.source)
}

/// Redirects up to `amount` damage to Daughter of Autumn (`UsageType.ONE_USAGE_ABSOLUTE`)
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let initial = cx.arg_int(1).unwrap_or(1);
    let left = cx.left(game, initial);
    if left <= 0 || ev.amount <= 0 {
        return false;
    }
    let orig = ev.amount;
    let redir = orig.min(left);
    cx.set_left(game, 0);
    ev.amount = redir;
    redirect_damage(game, ev, cx.source);
    if redir >= orig {
        true
    } else {
        ev.amount = orig - redir;
        false
    }
}
