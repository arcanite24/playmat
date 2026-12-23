//! Purgatory: "Whenever a nontoken creature is put into your graveyard from the battlefield, exile that card.
//! At the beginning of your upkeep, you may pay {4} and 2 life. If you do, return a card exiled with Purgatory to
//! the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "Purgatory.PurgatoryTriggeredAbility",
        "new PutIntoGraveFromBattlefieldAllTriggeredAbility(new PurgatoryExileEffect(), false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.CARD, true)",
        owned_nontoken_creature_died,
    ),
    Handler::effect("Purgatory.PurgatoryExileEffect", exile_from_gy),
    Handler::effect("Purgatory.PurgatoryReturnEffect", return_exiled),
];

fn owned_nontoken_creature_died(game: &Game, item: &StackItem) -> bool {
    let Some(Target::Obj(id)) = item.targets.first().and_then(|v| v.first()) else {
        return false;
    };
    let o = game.obj(*id);
    !o.token && o.owner == item.controller
}

fn exile_from_gy(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let (src, zcc) = cx.source;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        game.obj_mut(card).exiled_with = Some((src, zcc));
        if !game.obj(card).token {
            game.exiled_for_source.push((src, zcc, card));
        }
    }
    Some(())
}

fn return_exiled(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let candidates: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| game.obj(c).zone == Zone::Exile && game.obj(c).exiled_with == Some((src, zcc)))
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &candidates, &candidates, 1, 1, "card exiled with Purgatory")?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Exile {
            put_onto_battlefield(game, d, card, you);
        }
    }
    Some(())
}
