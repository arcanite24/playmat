//! Herald's Horn: "At the beginning of your upkeep, look at the top card of your library. If it's a creature card of
//! the chosen type, you may reveal it and put it into your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HeraldsHorn.HeraldsHornEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&top) = game.player(you).library.first() else {
        return Some(());
    };
    let Some(chosen_type) = game.obj(cx.source_id()).chosen_type.clone() else {
        return Some(());
    };
    if game.has_type(top, CardType::Creature) && game.has_subtype(top, &chosen_type) {
        let msg = "Reveal the top card of your library and put that card into your hand?";
        if choose_use(game, d, you, msg)? {
            let name = game.obj(top).name().to_string();
            game.move_to(top, Zone::Hand);
            if log::kept(game) {
                log::inform(game, format!("{} reveals {name} and puts it into their hand", log::player(you)));
            }
        }
    }
    Some(())
}
