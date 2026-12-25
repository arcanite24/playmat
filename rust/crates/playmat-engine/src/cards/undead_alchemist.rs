//! Undead Alchemist: "If a Zombie you control would deal combat damage to a player, instead that player mills that
//! many cards. Whenever a creature card is put into an opponent's graveyard from their library, exile that card and
//! create a 2/2 black Zombie creature token."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "UndeadAlchemist.UndeadAlchemistEffect",
        &[EventType::DamagePlayer],
        applies,
        replace,
    ),
    Handler::trigger(
        "UndeadAlchemist.UndeadAlchemistTriggeredAbility",
        "new PutCardIntoGraveFromAnywhereAllTriggeredAbility(new ExileTargetEffect(), false, StaticFilters.FILTER_CARD_CREATURE, TargetController.OPPONENT, SetTargetPointer.CARD)",
        from_library,
    ),
];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.kind != EventType::DamagePlayer || !ev.combat {
        return false;
    }
    let Some(src) = ev.source else {
        return false;
    };
    let o = game.obj(src);
    o.zone == Zone::Battlefield
        && o.controller == cx.controller
        && game.has_subtype(src, "Zombie")
}

fn replace(game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    if ev.amount > 0 {
        mill_cards(game, ev.player, ev.amount as usize);
    }
    true
}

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
    owner != item.controller && game.watch.library_to_graveyard.contains(&owner)
}
