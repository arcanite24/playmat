//! Gale's Redirection: "Exile target spell, then roll a d20 and add that spell's mana value.
//! 1-14 | You may cast the exiled card for as long as it remains exiled, and you may spend mana as though it were mana
//! of any color to cast that spell.
//! 15+ | You may cast the exiled card without paying its mana cost for as long as it remains exiled."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GalesRedirection.GalesRedirectionEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let mv = game.obj(spell).def.mana_value() as i32;
    game.move_to(spell, Zone::Exile);
    let result = roll_die(game, you, 20, src) + mv;
    if game.obj(spell).zone != Zone::Exile {
        return Some(());
    }
    if result >= 15 {
        let o = game.obj_mut(spell);
        o.may_play = Some((you, u32::MAX));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.play_free = true;
    } else if result >= 1 {
        let o = game.obj_mut(spell);
        o.may_play = Some((you, u32::MAX));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.any_mana = true;
        o.cast_only = true;
    }
    Some(())
}
