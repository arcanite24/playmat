//! Transmutation Font: "{T}: Create your choice of a Blood token, a Clue token, or a Food token."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TransmutationFont.TransmutationFontEffect", apply)
        .tokens(&["BloodToken", "ClueArtifactToken", "FoodToken"]),
];

/// Prompts the controller to choose Blood, Clue, or Food, then creates one token of that type.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices: Vec<String> = ["Blood", "Clue", "Food"].iter().map(|s| s.to_string()).collect();
    let q = Query::Choice { message: "Choose a token to create".into(), choices: choices.clone() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) if choices.contains(&t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let idx = match chosen.as_str() {
        "Blood" => 0,
        "Clue" => 1,
        _ => 2,
    };
    let Some(token) = cx.tokens.get(idx) else {
        return Some(());
    };
    cx.create_tokens(game, d, token, 1);
    if d.stopped() {
        return None;
    }
    Some(())
}
