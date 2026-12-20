//! Storm of Souls: "Return all creature cards from your graveyard to the battlefield. Each of them is a 1/1 Spirit
//! with flying in addition to its other types."

use super::*;
use crate::state::ResolvedStatic;

const CHANGE_EFFECT: &str = "StormOfSouls.StormOfSoulsChangeCreatureEffect";
const EXTRA_LAYERS: &[Layer] = &[Layer::Ability(add_flying), Layer::SetPt(set_pt)];

pub const HANDLERS: &[Handler] = &[
    Handler::effect("StormOfSouls.StormOfSoulsReturnEffect", apply),
    Handler::continuous(CHANGE_EFFECT, affects, Layer::Type(add_spirit)).and_layers(EXTRA_LAYERS).lasting(),
];

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield
        && cx.targets.iter().any(|(t, zcc)| *t == Target::Obj(id) && game.obj(id).zcc == *zcc)
}

fn add_spirit(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<String> {
    vec!["Spirit".to_string()]
}

fn add_flying(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::FlyingAbility]
}

fn set_pt(_game: &Game, _cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (1, 1)
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|c| game.has_type(*c, CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    if !put_cards(game, d, you, &creatures, crate::card::PutCards::Battlefield) {
        return None;
    }
    let targets: Vec<(Target, u32)> = creatures
        .into_iter()
        .filter(|c| game.obj(*c).zone == Zone::Battlefield)
        .map(|c| (Target::Obj(c), game.obj(c).zcc))
        .collect();
    if !targets.is_empty() {
        if let Ok(handler) = serde_json::from_value::<StaticHandler>(serde_json::json!(CHANGE_EFFECT)) {
            let timestamp = game.timestamp();
            game.card_statics.push(ResolvedStatic {
                effect: EffectDef::CardStatic {
                    handler,
                    args: Vec::new(),
                    effects: Vec::new(),
                    filters: Vec::new(),
                    abilities: Vec::new(),
                },
                source: cx.source_id(),
                controller: you,
                timestamp,
                targets,
                until_turn_of: None,
                lasting: true,
            });
        }
    }
    Some(())
}
