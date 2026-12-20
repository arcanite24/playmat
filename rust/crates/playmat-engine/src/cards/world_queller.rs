//! World Queller: "At the beginning of your upkeep, you may choose a card type. If you do, each player sacrifices a
//! permanent of that type."

use super::*;

const CARD_TYPES: &[&str] =
    &["Artifact", "Creature", "Enchantment", "Instant", "Land", "Planeswalker", "Sorcery", "Kindred"];

pub const HANDLERS: &[Handler] = &[Handler::effect("WorldQueller.WorldQuellerEffect", apply)];

/// Prompts the controller to choose a card type while World Queller is on the battlefield, has each player choose a
/// permanent they control of that type, then sacrifices all chosen permanents together.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let choices: Vec<String> = CARD_TYPES.iter().map(|s| (*s).to_string()).collect();
    let q = Query::Choice { message: "Choose a card type".into(), choices };
    let chosen_type = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
    };
    let card_type = match chosen_type.as_str() {
        "Artifact" => CardType::Artifact,
        "Creature" => CardType::Creature,
        "Enchantment" => CardType::Enchantment,
        "Instant" => CardType::Instant,
        "Land" => CardType::Land,
        "Planeswalker" => CardType::Planeswalker,
        "Sorcery" => CardType::Sorcery,
        "Kindred" => CardType::Kindred,
        _ => return Some(()),
    };
    let rule = item_rule(game, cx.item);
    let n = game.seats();
    let players: Vec<Seat> = (0..n).map(|k| (you + k) % n).filter(|&p| !game.player(p).lost).collect();
    let mut chosen = Vec::new();
    for player in players {
        let perms: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| game.obj(p).controller == player && game.has_type(p, card_type))
            .collect();
        if !perms.is_empty() {
            let picked = choose_cards(game, d, player, &perms, &perms, 1, 1, &rule)?;
            if let Some(&perm) = picked.first() {
                chosen.push(perm);
            }
        }
    }
    let all: Vec<ObjId> = game.battlefield.iter().copied().collect();
    for perm in all {
        if chosen.contains(&perm) && game.obj(perm).zone == Zone::Battlefield {
            sacrifice(game, perm);
        }
    }
    Some(())
}
