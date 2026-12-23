//! Yuriko, the Tiger's Shadow: "Whenever a Ninja you control deals combat damage to a player, reveal the top card
//! of your library and put that card into your hand. Each opponent loses life equal to that card's mana value."

use super::*;
use crate::state::Revealed;

pub const HANDLERS: &[Handler] = &[Handler::effect("YurikoTheTigersShadow.YurikoTheTigersShadowEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&top) = game.player(you).library.first() else {
        return Some(());
    };
    let zcc = game.obj(cx.source_id()).zcc;
    game.revealed.push(Revealed { source: cx.source_id(), zcc, paren: false, cards: vec![(top, Zone::Library)] });
    let mv = game.obj(top).def.mana_value() as i32;
    game.move_to(top, Zone::Hand);
    for seat in 0..game.seats() {
        if seat != you && !game.player(seat).lost && mv > 0 {
            lose_life(game, seat, mv);
        }
    }
    Some(())
}
