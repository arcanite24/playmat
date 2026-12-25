//! Rampant Frogantua:
//! - "Rampant Frogantua gets +10/+10 for each player who has lost the game."
//! - "Whenever Rampant Frogantua deals combat damage to a player, you may mill that many cards. Put any number of land
//!   cards from among them onto the battlefield tapped."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::value("RampantFrogantua.RampantFrogantuaValue", value),
    Handler::effect("RampantFrogantua.RampantFrogantuaEffect", apply),
];

fn value(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    if game.over && game.seats() <= 2 {
        return 0;
    }
    let lost = (0..game.seats()).filter(|&p| game.player(p).lost).count() as i32;
    10 * lost
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let amount = cx.item.x.max(0) as usize;
    if amount == 0 {
        return Some(());
    }
    let top: Vec<ObjId> = game.player(you).library.iter().take(amount).copied().collect();
    let mut milled = Vec::new();
    for id in top {
        game.move_to(id, Zone::Graveyard);
        milled.push(id);
    }
    let lands: Vec<ObjId> = milled
        .into_iter()
        .filter(|&id| game.obj(id).def.is(CardType::Land))
        .collect();
    if lands.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(
        game,
        d,
        you,
        &lands,
        &lands,
        0,
        lands.len(),
        "land cards to put onto the battlefield tapped",
    )?;
    if !put_cards(game, d, you, &chosen, crate::card::PutCards::BattlefieldTapped) {
        return None;
    }
    Some(())
}
