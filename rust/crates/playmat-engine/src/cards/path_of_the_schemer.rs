//! Path of the Schemer: "Each player mills two cards. Then you put a creature card from a graveyard onto the
//! battlefield under your control. It's an artifact in addition to its other types."

use super::*;
use crate::card::PutCards;
use crate::state::ResolvedStatic;

const MAKE_ARTIFACT: &str = "PathOfTheSchemer.MakeArtifact";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PathOfTheSchemer.PathOfTheSchemerEffect", apply),
    Handler::continuous(MAKE_ARTIFACT, is_target, Layer::CardType(add_artifact)).lasting(),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut candidates = Vec::new();
    for seat in 0..game.seats() {
        for &c in &game.player(seat).graveyard {
            if game.has_type(c, CardType::Creature) {
                candidates.push(c);
            }
        }
    }
    if candidates.is_empty() {
        return Some(());
    }
    let picked = choose_cards(game, d, you, &candidates, &candidates, 1, 1, "creature card from a graveyard")?;
    let Some(&card) = picked.first() else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    if !put_cards(game, d, you, &[card], PutCards::Battlefield) {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield {
        let zcc = game.obj(card).zcc;
        let handler: StaticHandler = serde_json::from_value(serde_json::json!(MAKE_ARTIFACT)).ok()?;
        let eff = EffectDef::CardStatic {
            handler,
            args: Vec::new(),
            effects: Vec::new(),
            filters: Vec::new(),
            abilities: Vec::new(),
        };
        let ts = game.timestamp();
        game.card_statics.push(ResolvedStatic {
            effect: eff,
            source: cx.source_id(),
            controller: you,
            timestamp: ts,
            targets: vec![(Target::Obj(card), zcc)],
            until_turn_of: None,
            lasting: true,
        });
    }
    Some(())
}

fn is_target(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.target_obj(game, 0) == Some(id)
}

fn add_artifact(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Artifact]
}
