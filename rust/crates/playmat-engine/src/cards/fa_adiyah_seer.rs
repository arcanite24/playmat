//! Fa'adiyah Seer: "{T}: Draw a card and reveal it. If it isn't a land card, discard it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FaadiyahSeer.FaadiyahSeerEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let top = game.player(controller).library.first().copied();
    let before_drawn = game.player(controller).drawn;
    draw(game, controller, 1);
    if game.player(controller).drawn.saturating_sub(before_drawn) != 1 {
        return Some(());
    }
    let Some(card) = top else { return Some(()) };
    if log::kept(game) {
        log::inform(game, format!("{} reveals {}", log::player(controller), log::object(game, card)));
    }
    if !game.obj(card).def.is(CardType::Land) && game.obj(card).zone == Zone::Hand {
        discard_card(game, controller, card);
    }
    Some(())
}
