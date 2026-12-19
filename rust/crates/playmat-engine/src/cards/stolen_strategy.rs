//! Stolen Strategy: "At the beginning of your upkeep, exile the top card of each opponent's library. Until end of turn,
//! you may cast nonland cards from among those exiled cards, and you may spend mana as though it were mana of any color
//! to cast those spells."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StolenStrategy.StolenStrategyEffect", apply)];

/// Exiles the top card of each opponent's library and lets the controller cast the nonland ones until end of turn
/// using mana of any color.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let turn = game.turn;
    for opp in game.opponents_of(you) {
        let Some(card) = game.player(opp).library.first().copied() else {
            continue;
        };
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            let is_land = game.has_type(card, CardType::Land);
            let o = game.obj_mut(card);
            o.exiled_with = Some((src, zcc));
            if !is_land {
                o.may_play = Some((you, turn));
                o.may_play_end_step = false;
                o.may_play_while = None;
                o.any_mana = true;
                o.cast_only = true;
            }
            game.exiled_for_source.push((src, zcc, card));
        }
    }
    Some(())
}
