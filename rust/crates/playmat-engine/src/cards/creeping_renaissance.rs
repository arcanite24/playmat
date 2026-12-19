//! Creeping Renaissance: "Choose a permanent type. Return all cards of the chosen type from your graveyard to your
//! hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CreepingRenaissance.CreepingRenaissanceEffect", apply)];

const PERMANENT_TYPES: &[&str] = &["Artifact", "Battle", "Creature", "Enchantment", "Land", "Planeswalker"];

fn permanent_type_from_name(name: &str) -> Option<CardType> {
    match name.to_ascii_lowercase().as_str() {
        "artifact" => Some(CardType::Artifact),
        "battle" => Some(CardType::Battle),
        "creature" => Some(CardType::Creature),
        "enchantment" => Some(CardType::Enchantment),
        "land" => Some(CardType::Land),
        "planeswalker" => Some(CardType::Planeswalker),
        _ => None,
    }
}

/// Prompts the controller to choose a permanent type and returns all cards of that type from their graveyard to hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices: Vec<String> = PERMANENT_TYPES.iter().map(|s| (*s).to_string()).collect();
    let q = Query::Choice { message: "Choose a permanent type".into(), choices };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let Some(card_type) = permanent_type_from_name(&chosen) else { return Some(()) };
    let cards: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, card_type))
        .collect();
    for c in cards {
        game.move_to(c, Zone::Hand);
    }
    Some(())
}
