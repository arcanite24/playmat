//! Curse of Hospitality: "Creatures attacking enchanted player have trample. Whenever a creature deals combat
//! damage to enchanted player, that player exiles the top card of their library. Until end of turn, that creature's
//! controller may play that card and they may spend mana as though it were mana of any color to cast that spell."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("CurseOfHospitality.CurseOfHospitalityPredicate", attacking_enchanted),
    Handler::trigger(
        "CurseOfHospitality.CurseOfHospitalityTriggeredAbility",
        "new DealsDamageToAPlayerAllTriggeredAbility(new CurseOfHospitalityEffect(), StaticFilters.FILTER_PERMANENT_CREATURE, false, SetTargetPointer.PERMANENT, true, false, TargetController.ANY)",
        damaged_enchanted,
    ),
    Handler::effect("CurseOfHospitality.CurseOfHospitalityEffect", exile_top_may_play),
];

/// True when `id` is attacking the player enchanted by `source` directly (not a planeswalker or battle).
fn attacking_enchanted(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    let s = game.obj(src);
    if s.zone != Zone::Battlefield {
        return false;
    }
    let Some(enchanted) = s.attached_to_player else { return false };
    let o = game.obj(id);
    o.attacking == Some(enchanted) && o.attacking_pw.is_none()
}

/// Checks that the damaging creature attacked the enchanted player (no intervening-if recheck on resolve).
fn damaged_enchanted(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let s = game.obj(item.card);
    if s.zone != Zone::Battlefield || item.ability.is_some_and(|(_, z)| s.zcc != z) {
        return false;
    }
    let Some(enchanted) = s.attached_to_player else { return false };
    let Some(Target::Obj(attacker)) = item.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    let o = game.obj(attacker);
    o.attacking == Some(enchanted) && o.attacking_pw.is_none()
}

/// Enchanted player exiles the top card of their library; until end of turn, the damaging creature's controller may
/// play it and spend mana as though it were mana of any color to cast it.
fn exile_top_may_play(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = game.obj(cx.source_id());
    let enchanted = if src.zone == Zone::Battlefield { src.attached_to_player } else { src.lki_attached_to_player };
    let Some(enchanted) = enchanted else { return Some(()) };
    let Some(card) = game.player(enchanted).library.first().copied() else { return Some(()) };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let Some(attacker) = cx.obj(0) else { return Some(()) };
    let caster = game.obj(attacker).controller;
    let turn = game.turn;
    let o = game.obj_mut(card);
    o.may_play = Some((caster, turn));
    o.may_play_end_step = false;
    o.may_play_while = None;
    o.may_play_if = None;
    o.cast_only = false;
    o.any_mana = true;
    Some(())
}
