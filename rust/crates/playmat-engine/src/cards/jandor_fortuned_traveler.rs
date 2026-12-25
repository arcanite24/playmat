//! Jandor, Fortuned Traveler: "Each Beast, Camel, Horse, Elephant, and Wolf creature you control is a Mount in
//! addition to its other types and has saddle 2. Whenever a Mount attacks, it gets +2/+2 until end of turn, you draw
//! a card, and you create a Food token."

use super::*;

const MOUNT_SUBTYPES: [&str; 5] = ["Beast", "Camel", "Horse", "Elephant", "Wolf"];

pub const HANDLERS: &[Handler] = &[
    Handler::continuous(
        "JandorFortunedTraveler.JandorFortunedTravelerEffect",
        is_matching_creature,
        Layer::Type(add_mount),
    )
    .and_layers(&[Layer::Ability(saddle_two)]),
    Handler::predicate("SaddledPredicate", is_saddled),
];

fn is_saddled(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let mark = format!("saddled{}", game.turn);
    game.obj(id).marks.contains(&mark)
}

fn is_matching_creature(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield
        && game.obj(id).controller == cx.controller
        && game.has_type(id, CardType::Creature)
        && MOUNT_SUBTYPES.iter().any(|st| game.has_subtype(id, st))
}

fn add_mount(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec!["Mount".into()]
}

fn saddle_two(_: &Game, _: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::ActivateAsSorceryActivatedAbility {
        effects: vec![EffectDef::SaddleEventEffect],
        cost: vec![CostDef::SaddleCost { value: 2 }],
        targets: Vec::new(),
        rule: "Saddle 2".into(),
        may_activate: None,
    }]
}
