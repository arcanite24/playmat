//! Prince of Thralls: "Whenever a permanent an opponent controls is put into a graveyard, put that card onto
//! the battlefield under your control unless that opponent pays 3 life."
//! (`PrinceOfThrallsTriggeredAbility`, `PrinceOfThrallsEffect`)

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "PrinceOfThralls.PrinceOfThrallsTriggeredAbility",
        "new PutIntoGraveFromBattlefieldAllTriggeredAbility($0, false, StaticFilters.FILTER_OPPONENTS_PERMANENT, true)",
        any_batch,
    ),
    Handler::effect("PrinceOfThralls.PrinceOfThrallsEffect", apply),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard || game.obj(card).token {
        return Some(());
    }
    let opp = game.obj(card).owner;
    if game.player(opp).life >= 3 {
        let name = game.obj(card).name().to_string();
        let prompt = format!("Pay 3 life or {name} enters the battlefield under your opponent's control?");
        if choose_use(game, d, opp, &prompt)? {
            lose_life(game, opp, 3);
            return Some(());
        }
    }
    if game.obj(card).zone == Zone::Graveyard {
        put_onto_battlefield(game, d, card, you);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
