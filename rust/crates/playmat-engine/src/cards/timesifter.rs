//! Timesifter: "At the beginning of each upkeep, each player exiles the top card of their library. The player who exiled
//! the card with the greatest mana value takes an extra turn after this one. If two or more players' cards are tied for
//! greatest, the tied players repeat this process until the tie is broken."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Timesifter.TimesifterEffect", apply)];

/// Each player in turn order starting with the controller exiles the top card of their library, repeating with tied
/// players until one player (or none, if all tied players run out of cards) remains, and gives that player an extra
/// turn after this one.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let mut players_exiling: Vec<Seat> = (0..n).map(|i| (you + i) % n).filter(|&s| !game.player(s).lost).collect();
    loop {
        let mut highest_cmc = i32::MIN;
        let mut players_with_highest: Vec<Seat> = Vec::new();
        for &p in &players_exiling {
            if let Some(card) = game.player(p).library.first().copied() {
                let cmc = game.obj(card).def.mana_value() as i32;
                game.move_to(card, Zone::Exile);
                if cmc > highest_cmc {
                    highest_cmc = cmc;
                    players_with_highest.clear();
                    players_with_highest.push(p);
                } else if cmc == highest_cmc {
                    players_with_highest.push(p);
                }
            }
        }
        players_exiling = players_with_highest;
        if players_exiling.len() <= 1 {
            break;
        }
    }
    for p in players_exiling {
        game.extra_turns.push(p);
    }
    Some(())
}
