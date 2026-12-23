//! Shield Dancer: "{2}{W}: The next time target attacking creature would deal combat damage to Shield Dancer this turn,
//! that creature deals that damage to itself instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "ShieldDancer.ShieldDancerRedirectionEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if cx.left(game, 1) <= 0 || !ev.combat {
        return false;
    }
    let Some(attacker) = cx.target_obj(game, 0) else {
        return false;
    };
    ev.target == Some(cx.source) && ev.source == Some(attacker) && ev.amount > 0
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(attacker) = cx.target_obj(game, 0) else {
        return false;
    };
    cx.set_left(game, 0);
    redirect_damage(game, ev, attacker);
    true
}
