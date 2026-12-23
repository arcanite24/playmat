//! Awakener Druid: "When Awakener Druid enters the battlefield, target Forest becomes a 4/5 green Treefolk creature
//! for as long as Awakener Druid remains on the battlefield. It's still a land."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "AwakenerDruid.AwakenerDruidBecomesCreatureEffect",
    affects,
    Layer::CardType(add_creature),
)
.and_layers(&[Layer::Type(add_treefolk), Layer::Color(set_green), Layer::SetPt(four_five)])
.on_start(point)
.lasting()];

/// Captures the target Forest and Awakener Druid with their zone-change counts when the effect resolves.
fn point(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let mut out = Vec::new();
    if let Some((Target::Obj(target), _)) = cx.targets.first() {
        out.push((Target::Obj(*target), game.obj(*target).zcc));
    }
    out.push((Target::Obj(cx.source), game.obj(cx.source).zcc));
    Some(out)
}

/// Applies to the targeted Forest while both it and Awakener Druid remain those permanents on the battlefield.
fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id)
        && game.obj(id).zone == Zone::Battlefield
        && cx.target_obj(game, 1).is_some_and(|s| game.obj(s).zone == Zone::Battlefield)
}

fn add_creature(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Creature]
}

fn add_treefolk(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec!["Treefolk".into()]
}

fn set_green(_: &Game, _: &StaticCx, _: ObjId) -> Option<(Vec<Color>, bool)> {
    Some((vec![Color::G], true))
}

fn four_five(_: &Game, _: &StaticCx, _: ObjId) -> (i32, i32) {
    (4, 5)
}
