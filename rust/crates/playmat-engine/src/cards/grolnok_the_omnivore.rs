//! Grolnok, the Omnivore: "Whenever a permanent card is put into your graveyard from your library, exile it with a
//! croak counter on it. You may play lands and cast spells from among cards you own in exile with croak counters on
//! them."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "GrolnokTheOmnivore.GrolnokTheOmnivoreTriggeredAbility",
        "new PutCardIntoGraveFromAnywhereAllTriggeredAbility(new GrolnokTheOmnivoreExileEffect(), false, StaticFilters.FILTER_CARD_PERMANENT, TargetController.YOU, SetTargetPointer.CARD)",
        from_library,
    ),
    Handler::effect("GrolnokTheOmnivore.GrolnokTheOmnivoreExileEffect", exile_with_croak),
    Handler::as_though(
        "GrolnokTheOmnivore.GrolnokTheOmnivorePlayEffect",
        AsThough::Play(play_croak),
    ),
];

fn from_library(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let Some(Target::Obj(card)) = item.targets.iter().flatten().find_map(|t| match *t {
        Target::Obj(o) => Some(Target::Obj(o)),
        Target::Player(_) => None,
    }) else {
        return false;
    };
    let zcc = game.obj(card).zcc;
    let from_bf = game
        .watch
        .to_graveyard
        .iter()
        .rev()
        .find(|&&(id, z, _)| id == card && z == zcc)
        .is_some_and(|&(_, _, bf)| bf);
    if from_bf || game.discarded_this_turn.contains(&(card, zcc)) {
        return false;
    }
    if game.watch.spells.iter().any(|s| s.card == card) {
        return false;
    }
    let owner = game.obj(card).owner;
    game.watch.library_to_graveyard.contains(&owner)
}

fn exile_with_croak(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        game.obj_mut(card).add_counters("croak", 1);
    }
    Some(())
}

fn play_croak(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(cx.source).zone != Zone::Battlefield {
        return None;
    }
    let o = game.obj(id);
    if o.zone == Zone::Exile && o.owner == cx.controller && o.counter("croak") > 0 {
        Some(PlayWay::default())
    } else {
        None
    }
}
