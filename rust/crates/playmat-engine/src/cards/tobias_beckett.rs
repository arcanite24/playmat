//! Tobias Beckett: "When Tobias Beckett enters, put a bounty counter on target creature an opponent controls.
//! Bounty - Whenever a creature an opponent controls with a bounty counter on it dies, exile the top card of that
//! player's library. You may cast cards exiled this way and spend mana as though it were mana of any type to cast
//! that spell."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TobiasBeckett.TobiasBeckettEffect", apply)];

/// Exiles the top card of the targeted player's library into this permanent's exile zone.
/// If it is not a land card, allows the controller to cast it while it remains exiled with mana of any type.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(that_player) = cx.player(0).or(cx.item.died.map(|(_, p)| p)) else { return Some(()) };
    let Some(card) = game.player(that_player).library.first().copied() else {
        return Some(());
    };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let is_land = game.obj(card).def.is(CardType::Land);
    let o = game.obj_mut(card);
    o.exiled_with = Some(cx.source);
    if !is_land {
        o.may_play = Some((you, u32::MAX));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.any_mana = true;
        o.cast_only = true;
    }
    Some(())
}
