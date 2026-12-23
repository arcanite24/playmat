//! Personal Incarnation: "{0}: The next 1 damage that would be dealt to Personal Incarnation this turn is dealt to
//! its owner instead. Only Personal Incarnation's owner may activate this ability. When Personal Incarnation dies,
//! its owner loses half their life, rounded up."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "PersonalIncarnation.PersonalIncarnationRedirectEffect",
        &[EventType::DamagePermanent],
        applies,
        replace,
    ),
    Handler::effect("PersonalIncarnation.PersonalIncarnationLoseHalfLifeEffect", lose_half_life),
];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DamagePermanent
        && ev.target == Some(cx.source)
        && ev.amount > 0
        && cx.left(game, 1) > 0
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let left = cx.left(game, 1);
    if left <= 0 || ev.amount <= 0 {
        return false;
    }
    let redirect = ev.amount.min(left);
    let owner = game.obj(cx.source).owner;
    ev.amount -= redirect;
    cx.set_left(game, left - redirect);
    if let Some(src) = ev.source {
        deal_damage(game, src, Target::Player(owner), redirect, ev.combat);
    }
    ev.amount == 0
}

fn lose_half_life(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let owner = game.obj(cx.source_id()).owner;
    let life = game.player(owner).life;
    let amount = if life <= 0 { 0 } else { (life + (life % 2)) / 2 };
    if amount > 0 {
        lose_life(game, owner, amount);
    }
    Some(())
}
