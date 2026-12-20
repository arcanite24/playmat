//! Scrying Glass: "{3}, {T}: Choose a number greater than 0 and a color. Target opponent reveals their hand. If that
//! opponent reveals exactly the chosen number of cards of the chosen color, you draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ScryingGlass.ScryingGlassEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let amount = loop {
        match ask(game, d, you, &Query::Amount { min: 1, max: i32::MAX }) {
            Answer::Int(n) if n >= 1 => break n,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let names = ["White", "Blue", "Black", "Red", "Green"];
    let choices: Vec<String> = names.iter().map(|n| n.to_string()).collect();
    let q = Query::Choice { message: "Choose color".into(), choices };
    let color = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => {
                if let Some(i) = names.iter().position(|n| *n == t) {
                    break Color::ALL[i];
                }
            }
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let hand = game.player(opp).hand.clone();
    if !hand.is_empty() {
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards: hand.iter().map(|c| (*c, Zone::Hand)).collect(),
        });
    }
    let count = hand.iter().filter(|c| game.colors(**c).contains(&color)).count() as i32;
    if count == amount {
        if log::kept(game) {
            let line = format!(
                "{} has chosen the exact number and color of the revealed cards from {}'s hand. They draw a card.",
                log::player(you),
                log::player(opp)
            );
            log::inform(game, line);
        }
        draw(game, you, 1);
    } else if log::kept(game) {
        let line = format!("{} has chosen incorrectly and will not draw a card.", log::player(you));
        log::inform(game, line);
    }
    Some(())
}
