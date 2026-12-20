//! Fertile Imagination: "Choose a card type. Target opponent reveals their hand. Create two 1/1 green Saproling
//! creature tokens for each card of the chosen type revealed this way."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("FertileImagination.FertileImaginationEffect", apply).tokens(&["SaprolingToken"])];

/// Prompts the controller to choose a card type, reveals the target opponent's hand, and creates two 1/1 green
/// Saproling tokens for each revealed card with that type.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let controller = cx.controller();
    let choices: Vec<String> = [
        "Artifact",
        "Creature",
        "Enchantment",
        "Instant",
        "Land",
        "Planeswalker",
        "Sorcery",
        "Kindred",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .collect();
    let q = Query::Choice { message: "Choose a card type".into(), choices };
    let chosen_type = loop {
        match ask(game, d, controller, &q) {
            Answer::Text(t) => match t.as_str() {
                "Artifact" => break CardType::Artifact,
                "Creature" => break CardType::Creature,
                "Enchantment" => break CardType::Enchantment,
                "Instant" => break CardType::Instant,
                "Land" => break CardType::Land,
                "Planeswalker" => break CardType::Planeswalker,
                "Sorcery" => break CardType::Sorcery,
                "Kindred" => break CardType::Kindred,
                _ => {}
            },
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
            source: cx.source.0,
            zcc: cx.source.1,
            paren: false,
            cards: hand.iter().map(|&c| (c, Zone::Hand)).collect(),
        });
    }
    let mut tokens_to_make = 0i32;
    for c in hand {
        if game.has_type(c, chosen_type) {
            tokens_to_make += 2;
        }
    }
    if log::kept(game) {
        let count_text = if tokens_to_make == 0 { "no".to_string() } else { tokens_to_make.to_string() };
        log::inform(
            game,
            format!(
                "{} creates {} 1/1 green Saproling creature tokens.",
                log::object(game, cx.source_id()),
                count_text
            ),
        );
    }
    if tokens_to_make > 0 {
        if let Some(tok) = cx.tokens.first() {
            cx.create_tokens(game, d, tok, tokens_to_make);
        }
    }
    Some(())
}
