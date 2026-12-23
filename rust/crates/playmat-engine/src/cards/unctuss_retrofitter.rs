//! Unctus's Retrofitter: "When Unctus's Retrofitter enters, up to one target artifact you control becomes an
//! artifact creature with base power and toughness 4/4 for as long as Unctus's Retrofitter remains on the
//! battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "UnctussRetrofitter.UnctussRetrofitterBecomesCreatureEffect",
    target_while_source_remains,
    Layer::CardType(artifact_creature),
)
.and_layers(&[Layer::SetPt(base_4_4)])
.on_start(capture_target_and_source)
.lasting()];

fn capture_target_and_source(game: &mut Game, _: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let Some((Target::Obj(target), _)) = cx.targets.first() else {
        return Some(Vec::new());
    };
    Some(vec![
        (Target::Obj(*target), game.obj(*target).zcc),
        (Target::Obj(cx.source), game.obj(cx.source).zcc),
    ])
}

fn target_while_source_remains(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id)
        && game.obj(id).zone == Zone::Battlefield
        && cx.target_obj(game, 1).is_some_and(|s| game.obj(s).zone == Zone::Battlefield)
}

fn artifact_creature(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Artifact, CardType::Creature]
}

fn base_4_4(_: &Game, _: &StaticCx, _: ObjId) -> (i32, i32) {
    (4, 4)
}
