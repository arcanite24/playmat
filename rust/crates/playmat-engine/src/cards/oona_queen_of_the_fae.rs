//! Oona, Queen of the Fae: "Flying. {X}{U/B}: Choose a color. Target opponent exiles the top X cards of their
//! library. For each card of the chosen color exiled this way, create a 1/1 blue and black Faerie Rogue creature token
//! with flying."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("OonaQueenOfTheFae.OonaQueenOfTheFaeEffect", apply).tokens(&["OonaQueenFaerieRogueToken"]),
];

const NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// Prompts for a color, exiles the top X cards of target opponent's library, and creates a Faerie Rogue token for each
/// exiled card of the chosen color.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    if game.player(opp).lost {
        return Some(());
    }
    let choices: Vec<String> = NAMES.iter().map(|n| n.to_string()).collect();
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
    };
    let color = Color::ALL[k];
    let x = cx.item.x.max(0) as usize;
    let to_exile: Vec<ObjId> = game.player(opp).library.iter().copied().take(x).collect();
    let mut matches = 0i32;
    for &c in &to_exile {
        if game.colors(c).contains(&color) {
            matches += 1;
        }
    }
    for c in to_exile {
        if game.obj(c).zone == Zone::Library {
            game.move_to(c, Zone::Exile);
        }
    }
    if matches > 0 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, matches);
            if d.stopped() {
                return None;
            }
        }
    }
    if log::kept(game) {
        log::inform(game, format!("Oona: {matches} Token{} created", if matches != 1 { "s" } else { "" }));
    }
    Some(())
}
