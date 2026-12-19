//! Scholar of Combustion: "When Scholar of Combustion enters, exile up to one target instant or
//! sorcery card from your graveyard. You may cast that card until the end of your next turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ScholarOfCombustion.ScholarOfCombustionEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let yours = game.active == Some(you);
    let until = if yours { game.turn + game.seats() as u32 } else { game.turn + 1 };
    let o = game.obj_mut(card);
    o.may_play = Some((you, until));
    o.may_play_end_step = false;
    o.may_play_while = None;
    o.cast_only = true;
    o.any_mana = false;
    Some(())
}
