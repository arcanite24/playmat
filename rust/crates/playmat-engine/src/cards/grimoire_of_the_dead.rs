//! Grimoire of the Dead: "{1}, {T}, Discard a card: Put a study counter on Grimoire of the Dead. {T}, Remove three
//! study counters from Grimoire of the Dead and sacrifice it: Put all creature cards from all graveyards onto the
//! battlefield under your control. They're black Zombies in addition to their other colors and types."

use super::*;
use crate::card::PutCards;
use crate::state::ResolvedStatic;

const CONTINUOUS: &str = "GrimoireOfTheDead.GrimoireOfTheDeadEffect2";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("GrimoireOfTheDead.GrimoireOfTheDeadEffect", apply),
    Handler::continuous(CONTINUOUS, is_reanimated, Layer::Type(add_zombie))
        .and_layers(&[Layer::Color(add_black)]),
];

/// Moves all creature cards from all graveyards onto the battlefield under the controller's control as black Zombies
/// in addition to their other colors and types.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut cards = Vec::new();
    for k in 0..seats {
        let p = (you + k) % seats;
        for &c in &game.player(p).graveyard {
            if game.has_type(c, CardType::Creature) {
                cards.push(c);
            }
        }
    }
    if cards.is_empty() {
        return Some(());
    }
    let handler: StaticHandler = serde_json::from_value(serde_json::json!(CONTINUOUS)).ok()?;
    let effect = EffectDef::CardStatic {
        handler,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    for &c in &cards {
        let next_zcc = game.obj(c).zcc + 1;
        let ts = game.timestamp();
        game.card_statics.push(ResolvedStatic {
            effect: effect.clone(),
            source: cx.source_id(),
            controller: you,
            timestamp: ts,
            targets: vec![(Target::Obj(c), next_zcc)],
            until_turn_of: None,
            lasting: true,
        });
    }
    if !put_cards(game, d, you, &cards, PutCards::Battlefield) {
        return None;
    }
    Some(())
}

/// Applies to the reanimated permanent while it stays on the battlefield with the matching zone-change count.
fn is_reanimated(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.target_obj(game, 0) == Some(id)
}

/// Adds the Zombie subtype (layer 4).
fn add_zombie(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<String> {
    vec!["Zombie".into()]
}

/// Adds black in addition to other colors (layer 5).
fn add_black(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<(Vec<Color>, bool)> {
    Some((vec![Color::B], false))
}
