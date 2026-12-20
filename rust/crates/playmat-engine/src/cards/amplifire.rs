//! Amplifire: "At the beginning of your upkeep, reveal cards from the top of your library until you reveal a
//! creature card. Until your next turn, Amplifire's base power becomes twice that card's power and its base
//! toughness becomes twice that card's toughness. Put the revealed cards on the bottom of your library in a random
//! order."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Amplifire.AmplifireEffect", apply),
    Handler::continuous("Amplifire.AmplifirePtEffect", is_source, Layer::SetPt(set_pt)).until_your_next_turn(),
];

/// Reveal from the top of your library until a creature card; if found and Amplifire is still on the battlefield,
/// set its base power and toughness to twice that card's until your next turn; put all revealed cards on the bottom
/// of your library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut revealed = Vec::new();
    let mut last_creature = None;
    for c in game.player(you).library.clone() {
        revealed.push(c);
        if game.has_type(c, CardType::Creature) {
            last_creature = Some(c);
            break;
        }
    }
    if !revealed.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let cards = revealed.iter().map(|c| (*c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards });
    }
    if let Some(card) = last_creature {
        if cx.source_on_battlefield(game) {
            let power = 2 * game.obj(card).def.power;
            let toughness = 2 * game.obj(card).def.toughness;
            let handler = serde_json::from_value(serde_json::json!("Amplifire.AmplifirePtEffect")).ok()?;
            let e = EffectDef::CardStatic {
                handler,
                args: vec![power.to_string(), toughness.to_string()],
                effects: Vec::new(),
                filters: Vec::new(),
                abilities: Vec::new(),
            };
            cx.run_on(game, d, &[e], vec![Target::Obj(cx.source_id())]);
        }
    }
    if !revealed.is_empty() && !put_cards(game, d, you, &revealed, crate::card::PutCards::BottomRandom) {
        return None;
    }
    Some(())
}

/// Amplifire while it is still the same permanent
fn is_source(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id)
}

/// Twice the revealed creature card's power and toughness (layer 7b)
fn set_pt(_: &Game, cx: &StaticCx, _: ObjId) -> (i32, i32) {
    (cx.arg_int(0).unwrap_or(0), cx.arg_int(1).unwrap_or(0))
}
