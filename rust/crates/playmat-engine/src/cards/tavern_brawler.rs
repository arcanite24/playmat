//! Tavern Brawler: "Commander creatures you own have 'At the beginning of your upkeep, exile the top card of your
//! library. This creature gets +X/+0 until end of turn, where X is that card's mana value. You may play that card
//! this turn.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TavernBrawler.TavernBrawlerEffect", apply)];

/// Exiles the top card of the controller's library, boosts the source creature +X/+0 until end of turn (where X is
/// that card's mana value), and allows the controller to play that card this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(card) = game.player(you).library.first().copied() else {
        return Some(());
    };
    let mv = game.obj(card).def.mana_value() as i32;
    game.move_to(card, Zone::Exile);
    boost(game, src, mv, 0, Duration::EndOfTurn);
    if game.obj(card).zone == Zone::Exile {
        let turn = game.turn;
        let o = game.obj_mut(card);
        o.may_play = Some((you, turn));
        o.may_play_end_step = false;
        o.may_play_while = None;
    }
    Some(())
}
