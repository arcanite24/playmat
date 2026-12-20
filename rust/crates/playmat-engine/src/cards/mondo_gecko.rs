//! Mondo Gecko: "{1}, Discard a card: Until end of turn, Mondo Gecko becomes the color of your choice and gains
//! hexproof from that color. Whenever Mondo Gecko deals combat damage to a player, draw a card for each color among
//! permanents you control."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("MondoGecko.MondoGeckoEffect", apply)];

const NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// `ChoiceColor(true)` ("Choose color"), then until end of turn, {this} becomes that color
/// (`BecomesColorSourceEffect`) and gains hexproof from that color (`HexproofBaseAbility.getFirstFromColor`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let choices: Vec<String> = NAMES.iter().map(|n| n.to_string()).collect();
    let q = Query::Choice { message: "Choose color".into(), choices };
    let k = loop {
        match ask(game, d, cx.controller(), &q) {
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
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let (id, zcc) = cx.source;
    game.color_overrides.push((id, zcc, vec![Color::ALL[k]], false, true));
    let from = NAMES[k].to_lowercase();
    let hexproof = AbilityDef::HexproofFromAbility { rule: format!("hexproof from {from}"), from };
    Arc::make_mut(&mut game.grants).push(crate::state::Grant {
        target: id,
        zcc,
        ability: hexproof,
        until_end_of_turn: true,
        until_turn_of: None,
    });
    Some(())
}
