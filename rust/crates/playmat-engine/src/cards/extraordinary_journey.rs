//! Extraordinary Journey: "When Extraordinary Journey enters, exile up to X target creatures. For each of those cards,
//! its owner may play it for as long as it remains exiled. Whenever one or more nontoken creatures enter, if one or
//! more of them entered from exile or was cast from exile, you draw a card. This ability triggers only once each
//! turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ExtraordinaryJourney.ExtraordinaryJourneyEffect", apply),
    Handler::trigger(
        "ExtraordinaryJourney.ExtraordinaryJourneyTriggeredAbility",
        "new EntersBattlefieldAllTriggeredAbility(new DrawCardSourceControllerEffect(1, true), StaticFilters.FILTER_PERMANENT_CREATURE).setTriggersLimitEachTurn(1)",
        entered_from_exile,
    ),
];

/// Exiles each still-on-battlefield target creature; each resulting nontoken card in exile may be played by its owner
/// for as long as it remains exiled (`Duration.Custom`, no `any_mana`, not `cast_only`).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let gone: Vec<ObjId> = cx.objs(0).into_iter().filter(|o| game.obj(*o).zone == Zone::Battlefield).collect();
    if gone.is_empty() {
        return Some(());
    }
    for &o in &gone {
        game.move_to(o, Zone::Exile);
    }
    for card in gone {
        if game.obj(card).zone == Zone::Exile && !game.obj(card).token {
            let o = game.obj_mut(card);
            let owner = o.owner;
            o.may_play = Some((owner, u32::MAX));
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.may_play_if = None;
            o.cast_only = false;
            o.any_mana = false;
        }
    }
    Some(())
}

/// Checks whether the entering creature entered directly from exile or was a spell cast from exile.
/// Matches Java's `ExtraordinaryJourneyTriggeredAbility.checkTrigger` (no intervening-if recheck on resolve,
/// and no `!permanent.isToken()` check).
fn entered_from_exile(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(e) = item.entering else { return false };
    let o = game.obj(e);
    match o.entered_from {
        Some(Zone::Exile) => true,
        Some(Zone::Stack) => o.cast_from == Some(Zone::Exile),
        _ => false,
    }
}
