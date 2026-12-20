//! The Third Doctor: "Trample. The Third Doctor gets +1/+1 for each noncreature token you control. When The Third
//! Doctor enters the battlefield, create your choice of a Clue token, a Food token, or a Treasure token."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TheThirdDoctor.TheThirdDoctorEffect", apply)
        .tokens(&["ClueArtifactToken", "FoodToken", "TreasureToken"]),
];

/// Prompts the controller to choose Clue, Food, or Treasure, then creates one token of that type.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices: Vec<String> = ["Clue", "Food", "Treasure"].iter().map(|s| s.to_string()).collect();
    let q = Query::Choice { message: "Choose type of token to create".into(), choices: choices.clone() };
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
        "Clue" => 0,
        "Food" => 1,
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
