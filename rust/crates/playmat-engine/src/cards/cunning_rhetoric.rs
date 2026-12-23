//! Cunning Rhetoric: "Whenever an opponent attacks you and/or one or more planeswalkers you control, exile the top
//! card of that player's library. You may play that card for as long as it remains exiled, and you may spend mana as
//! though it were mana of any color to cast it."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "CunningRhetoric.CunningRhetoricTriggeredAbility",
        "new AttacksAllTriggeredAbility(new CunningRhetoricEffect(), false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PLAYER, true, true)",
        any_batch,
    ),
    Handler::effect("CunningRhetoric.CunningRhetoricEffect", apply),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let Some(card) = game.player(opp).library.first().copied() else {
        return Some(());
    };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let o = game.obj_mut(card);
        o.exiled_with = Some(cx.source);
        o.may_play = Some((you, u32::MAX));
        o.any_mana = true;
    }
    Some(())
}
