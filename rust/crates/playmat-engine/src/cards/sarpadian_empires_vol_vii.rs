//! Sarpadian Empires, Vol. VII: "As Sarpadian Empires, Vol. VII enters, choose white Citizen, blue Camarid, black
//! Thrull, red Goblin, or green Saproling. {3}, {T}: Create a 1/1 creature token of the chosen color and type."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SarpadianEmpiresVolVII.SarpadianEmpiresChooseTokenEffect", choose),
    Handler::effect("SarpadianEmpiresVolVII.SarpadianEmpiresCreateSelectedTokenEffect", create).tokens(&[
        "CitizenToken",
        "CamaridToken",
        "ThrullToken",
        "GoblinToken",
        "SaprolingToken",
    ]),
];

const WATCH_KEY: &str = "SarpadianEmpiresVolVII.choice";
const CHOICES: [&str; 5] = [
    "White Citizen",
    "Blue Camarid",
    "Black Thrull",
    "Red Goblin",
    "Green Saproling",
];

/// As it enters, chooses one of the five token types and records its index.
fn choose(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let choices: Vec<String> = CHOICES.iter().map(|s| (*s).to_string()).collect();
    let q = Query::Choice { message: "Choose token type".into(), choices: choices.clone() };
    let pick = loop {
        match ask(game, d, cx.controller(), &q) {
            Answer::Text(t) if choices.contains(&t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let idx = CHOICES.iter().position(|c| *c == pick).unwrap_or(0) as i32;
    game.set_game_watch(WATCH_KEY, cx.source_id(), idx);
    Some(())
}

/// Creates a 1/1 creature token of the chosen color and type.
fn create(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let idx = game.get_game_watch(WATCH_KEY, cx.source_id()).clamp(0, 4) as usize;
    let Some(token) = cx.tokens.get(idx) else {
        return Some(());
    };
    cx.create_tokens(game, d, token, 1);
    Some(())
}
