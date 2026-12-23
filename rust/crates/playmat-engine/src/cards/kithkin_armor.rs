//! Kithkin Armor: "Enchant creature. Enchanted creature can't be blocked by creatures with power 3 or greater.
//! Sacrifice Kithkin Armor: The next time a source of your choice would deal damage to enchanted creature this turn,
//! prevent that damage."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::pay_cost("KithkinArmor.KithkinArmorCost", can_pay, pay),
    Handler::restriction(
        "KithkinArmor.KithkinArmorRestrictionEffect",
        restriction_applies,
        &[Restrict::CantBeBlocked(cant_be_blocked)],
    ),
    Handler::replacement(
        "KithkinArmor.KithkinArmorPreventionEffect",
        &[EventType::DamagePlayer, EventType::DamagePermanent],
        prevention_applies,
        prevention_replace,
    )
    .on_start(choose_source),
];

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    let o = game.obj(cx.source);
    o.zone == Zone::Battlefield && o.controller == cx.seat && !o.phased_out
}

fn pay(game: &mut Game, _d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    if !can_pay(game, cx) {
        return Some(false);
    }
    sacrifice(game, cx.source);
    Some(game.obj(cx.source).zone != Zone::Battlefield)
}

fn restriction_applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let aura = game.obj(cx.source);
    aura.zone == Zone::Battlefield && aura.attached_to.is_some_and(|(t, _)| t == id)
}

fn cant_be_blocked(game: &Game, _cx: &StaticCx, _attacker: ObjId, blocker: ObjId) -> bool {
    game.power_toughness(blocker).0 >= 3
}

fn prevention_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) || cx.left(game, 1) <= 0 {
        return false;
    }
    let Some(chosen_src) = cx.target_obj(game, 0) else { return false };
    if ev.source != Some(chosen_src) {
        return false;
    }
    let aura = game.obj(cx.source);
    let Some((attached, zcc)) = aura.lki_attached_to.or(aura.attached_to) else {
        return false;
    };
    ev.target == Some(attached) && game.obj(attached).zone == Zone::Battlefield && game.obj(attached).zcc == zcc
}

fn prevention_replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    cx.set_left(game, 0);
    ev.amount == 0
}
