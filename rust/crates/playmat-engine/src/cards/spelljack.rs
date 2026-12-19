//! Spelljack: "Counter target spell. If that spell is countered this way, exile it instead of putting it into its
//! owner's graveyard. You may play it without paying its mana cost for as long as it remains exiled."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Spelljack.SpelljackEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone == Zone::Stack && !cant_be_countered(game, target) {
        note_countered(game, target, cx.source_id(), you);
        Arc::make_mut(&mut game.stack).retain(|i| i.card != target || i.ability.is_some() || i.delayed.is_some());
        game.move_to(target, Zone::Exile);
        if game.obj(target).zone == Zone::Exile && !game.obj(target).token {
            let o = game.obj_mut(target);
            o.may_play = Some((you, u32::MAX));
            o.play_free = true;
        }
    }
    Some(())
}
