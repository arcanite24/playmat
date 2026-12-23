//! Nim Deathmantle: "Equipped creature gets +2/+2, has intimidate, and is a black Zombie. Whenever a nontoken
//! creature is put into your graveyard from the battlefield, you may pay {4}. If you do, return that card to the
//! battlefield and attach Nim Deathmantle to it. Equip {4}."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "NimDeathmantle.NimDeathmantleTriggeredAbility",
        "new DiesCreatureTriggeredAbility(new NimDeathmantleEffect(), false, StaticFilters.FILTER_PERMANENT_CREATURE)",
        check_nontoken_owned,
    ),
    Handler::effect("NimDeathmantle.NimDeathmantleEffect", apply),
];

/// Matches a nontoken creature owned by the Equipment's controller dying.
fn check_nontoken_owned(game: &Game, item: &StackItem) -> bool {
    let Some((died, _)) = item.died else {
        return false;
    };
    !game.obj(died).token && game.obj(died).owner == item.controller
}

/// Offers paying {4}; if paid, returns the dead card from the graveyard to the battlefield and attaches this
/// Equipment to it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let eq = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some((card, _)) = cx.item.died else {
        return Some(());
    };
    let prompt = format!("{} - Pay {{4}}?", game.obj(eq).name());
    if !choose_use(game, d, you, &prompt)? {
        return Some(());
    }
    let Ok(cost) = ManaCost::parse("{4}") else {
        return Some(());
    };
    let before = game.clone();
    if !pay_mana(game, d, you, &cost) {
        *game = before;
        return if d.stopped() { None } else { Some(()) };
    }
    if game.obj(card).zone == Zone::Graveyard {
        put_onto_battlefield(game, d, card, you);
        if game.obj(card).zone == Zone::Battlefield && cx.source_on_battlefield(game) {
            let zcc = game.obj(card).zcc;
            game.attach_to(eq, card, zcc);
        }
    }
    Some(())
}
