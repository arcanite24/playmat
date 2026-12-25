//! Temur War Shaman: "Whenever a permanent you control is turned face up, if it's a creature, you may have it fight
//! target creature you don't control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "TemurWarShaman.TemurWarShamanTriggeredAbility",
        "new TurnedFaceUpAllTriggeredAbility(new TemurWarShamanFightEffect(), new FilterControlledCreaturePermanent(), true)",
        any_batch,
    ),
    Handler::effect("TemurWarShaman.TemurWarShamanFightEffect", fight),
];

/// Optionally has the turned-face-up creature you control fight target creature you don't control.
/// Because `choose_targets` replaces `item.targets` with the targeted opponent creature, the turned-face-up
/// permanent is read from `game.watch.turned_face_up_by`.
fn fight(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(b) = cx.obj(0) else { return Some(()) };
    let you = cx.controller();
    let Some(&(a, _)) = game.watch.turned_face_up_by.iter().rev().find(|&&(o, s)| {
        s == you
            && game.obj(o).zone == Zone::Battlefield
            && game.obj(o).controller == you
            && game.has_type(o, CardType::Creature)
    }) else {
        return Some(());
    };
    if a == b || game.obj(b).zone != Zone::Battlefield || !game.has_type(b, CardType::Creature) {
        return Some(());
    }
    let name_a = game.obj(a).name().to_string();
    let name_b = game.obj(b).name().to_string();
    if !choose_use(game, d, you, &format!("Have {name_a} fight {name_b}?"))? {
        return Some(());
    }
    let pb = game.power_toughness(b).0;
    let pa = game.power_toughness(a).0;
    deal_damage(game, b, Target::Obj(a), pb, false);
    let pa = pa.min(fight_lethal(game, b, a));
    deal_damage(game, a, Target::Obj(b), pa, false);
    fire_fight_triggers(game, a, b);
    Some(())
}
