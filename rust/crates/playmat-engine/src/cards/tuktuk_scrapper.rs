//! Tuktuk Scrapper: "Whenever Tuktuk Scrapper or another Ally you control enters, you may destroy target artifact.
//! If that artifact is put into a graveyard this way, Tuktuk Scrapper deals damage to that artifact's controller
//! equal to the number of Allies you control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "TuktukScrapper.TuktukScrapperTriggeredAbility",
        "new EntersBattlefieldAllTriggeredAbility(new TuktukScrapperEffect(), StaticFilters.FILTER_PERMANENT, true)",
        check_ally_enters,
    ),
    Handler::effect("TuktukScrapper.TuktukScrapperEffect", apply),
];

/// Matches this permanent or another Ally you control entering the battlefield.
fn check_ally_enters(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability && r.from_delayed == item.from_delayed)
    {
        return true;
    }
    let Some(entering) = item.entering else {
        return false;
    };
    if entering == item.card {
        return true;
    }
    game.obj(entering).controller == item.controller && game.has_subtype(entering, "Ally")
}

/// Destroys the targeted artifact; if it goes to a graveyard, deals damage to its former controller equal to the
/// number of Allies you control.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0).filter(|&o| game.obj(o).zone == Zone::Battlefield) else {
        return Some(());
    };
    let target_ctrl = game.obj(target).controller;
    destroy(game, target);
    if game.obj(target).zone == Zone::Graveyard {
        let you = cx.controller();
        let allies = game
            .battlefield
            .iter()
            .filter(|&&o| game.obj(o).controller == you && game.has_subtype(o, "Ally"))
            .count() as i32;
        if allies > 0 {
            deal_damage(game, cx.source_id(), Target::Player(target_ctrl), allies, false);
        }
    }
    Some(())
}
