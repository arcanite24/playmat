//! Goblin Machinist: "{2}{R}: Reveal cards from the top of your library until you reveal a nonland card. Goblin
//! Machinist gets +X/+0 until end of turn, where X is that card's mana value. Put the revealed cards on the bottom of
//! your library in any order."

use super::*;
use crate::card::PutCards;

pub const HANDLERS: &[Handler] = &[Handler::effect("GoblinMachinist.GoblinMachinistEffect", apply)];

/// Reveals from the top until a nonland card, gives Goblin Machinist +X/+0 until end of turn where X is its mana
/// value, then puts the revealed cards on the bottom in any order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut cards: Vec<ObjId> = Vec::new();
    let mut boost_amount: i32 = 0;
    for &c in &game.player(you).library {
        cards.push(c);
        if !game.obj(c).def.is(CardType::Land) {
            boost_amount = game.obj(c).def.mana_value() as i32;
            break;
        }
    }
    if boost_amount > 0 && cx.source_on_battlefield(game) {
        boost(game, src, boost_amount, 0, Duration::EndOfTurn);
    }
    if !cards.is_empty() {
        let zcc = game.obj(src).zcc;
        let shown = cards.iter().map(|c| (*c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: shown });
    }
    if !put_cards(game, d, you, &cards, PutCards::BottomAny) {
        return None;
    }
    Some(())
}
