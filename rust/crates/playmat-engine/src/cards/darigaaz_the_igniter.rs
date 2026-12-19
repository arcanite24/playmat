//! Darigaaz, the Igniter: "Whenever Darigaaz, the Igniter deals combat damage to a player, you may pay {2}{R}. If you
//! do, choose a color, then that player reveals their hand and Darigaaz deals damage to the player equal to the
//! number of cards of that color revealed this way."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("DarigaazTheIgniter.DarigaazTheIgniterEffect", apply)];

const NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// Chooses a color, reveals the damaged player's hand, and deals damage to that player equal to the number of cards
/// of that color in their hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices: Vec<String> = NAMES.iter().map(|n| (*n).to_string()).collect();
    let q = Query::Choice { message: "Choose color".into(), choices };
    let k = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => {
                if let Some(k) = NAMES.iter().position(|n| *n == t) {
                    break k;
                }
            }
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let color = Color::ALL[k];
    if log::kept(game) {
        log::inform(game, format!("{} chooses {}", log::player(you), NAMES[k]));
    }
    let Some(damaged_player) = cx.player(0) else { return Some(()) };
    let hand = game.player(damaged_player).hand.clone();
    if !hand.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let cards = hand.iter().map(|c| (*c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: true, cards });
    }
    let damage = hand.iter().filter(|c| game.colors(**c).contains(&color)).count() as i32;
    if damage > 0 {
        deal_damage(game, cx.source_id(), Target::Player(damaged_player), damage, false);
    }
    Some(())
}
