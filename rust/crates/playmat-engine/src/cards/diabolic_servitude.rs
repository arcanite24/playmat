//! Diabolic Servitude: "When Diabolic Servitude enters, return target creature card from your graveyard to the
//! battlefield. When the creature put onto the battlefield with Diabolic Servitude dies, exile it and return Diabolic
//! Servitude to its owner's hand. When Diabolic Servitude leaves the battlefield, exile the creature put onto the
//! battlefield with Diabolic Servitude."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("DiabolicServitude.DiabolicServitudeReturnCreatureEffect", apply),
    Handler::trigger(
        "DiabolicServitude.DiabolicServitudeCreatureDiesTriggeredAbility",
        "new DiesCreatureTriggeredAbility(new DiabolicServitudeExileCreatureEffect(), false)",
        chosen_died,
    ),
    Handler::effect("DiabolicServitude.DiabolicServitudeExileCreatureEffect", exile_and_return),
    Handler::effect("DiabolicServitude.DiabolicServitudeSourceLeftBattlefieldEffect", exile_on_leave),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let controller = cx.controller();
    enter_battlefield(game, d, card, controller, false);
    if game.obj(card).zone == Zone::Battlefield {
        let zcc = game.obj(card).zcc;
        game.obj_mut(cx.source_id()).chosen = Some((card, zcc));
    }
    Some(())
}

fn chosen_died(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some((died_id, _)) = item.died else { return false };
    let Some((chosen_id, chosen_zcc)) = game.obj(item.card).chosen else { return false };
    died_id == chosen_id && game.obj(died_id).zcc == chosen_zcc + 1
}

fn exile_and_return(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((chosen_id, chosen_zcc)) = game.obj(cx.source_id()).chosen else { return Some(()) };
    if game.obj(chosen_id).zone == Zone::Graveyard && game.obj(chosen_id).zcc == chosen_zcc + 1 {
        game.move_to(chosen_id, Zone::Exile);
    }
    if cx.source_on_battlefield(game) {
        game.move_to(cx.source_id(), Zone::Hand);
    }
    Some(())
}

fn exile_on_leave(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((chosen_id, chosen_zcc)) = game.obj(cx.source_id()).chosen else { return Some(()) };
    if game.obj(chosen_id).zone == Zone::Battlefield && game.obj(chosen_id).zcc == chosen_zcc {
        game.move_to(chosen_id, Zone::Exile);
    }
    Some(())
}
