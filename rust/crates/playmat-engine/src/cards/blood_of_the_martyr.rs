//! Blood of the Martyr: "Until end of turn, if damage would be dealt to any creature, you may have that damage dealt
//! to you instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "BloodOfTheMartyr.BloodOfTheMartyrEffect",
    &[EventType::DamagePermanent],
    applies,
    replace_d,
)];

fn applies(game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    ev.amount > 0 && ev.target.is_some_and(|t| game.obj(t).zone == Zone::Battlefield && game.has_type(t, CardType::Creature))
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let (Some(target), Some(source)) = (ev.target, ev.source) else {
        return Some(false);
    };
    let msg = format!(
        "Have {} damage dealt to you instead of {}?",
        ev.amount,
        log::object(game, target)
    );
    if !choose_use(game, d, cx.controller, &msg)? {
        return Some(false);
    }
    let mut applied = ev.applied.clone();
    applied.push(cx.source);
    game.damage_applied = Some(applied);
    deal_damage_with(game, source, Target::Player(cx.controller), ev.amount, ev.combat, !ev.preventable);
    Some(true)
}
