//! Skilled Animator: "When Skilled Animator enters the battlefield, target artifact you control becomes an artifact
//! creature with base power and toughness 5/5 for as long as Skilled Animator remains on the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "SkilledAnimator.SkilledAnimatorBecomesCreatureEffect",
    affects,
    Layer::CardType(artifact_creature),
)
.and_layers(&[Layer::SetPt(five_five)])
.on_start(point)
.lasting()];

/// Captures the target artifact and Skilled Animator with their zone-change counts when the effect resolves.
fn point(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let mut out = Vec::new();
    if let Some((Target::Obj(target), _)) = cx.targets.first() {
        out.push((Target::Obj(*target), game.obj(*target).zcc));
    }
    out.push((Target::Obj(cx.source), game.obj(cx.source).zcc));
    Some(out)
}

/// Applies to the targeted artifact for as long as both it and Skilled Animator remain those permanents on the
/// battlefield.
fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id)
        && game.obj(id).zone == Zone::Battlefield
        && cx.target_obj(game, 1).is_some_and(|s| game.obj(s).zone == Zone::Battlefield)
}

fn artifact_creature(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Artifact, CardType::Creature]
}

fn five_five(_: &Game, _: &StaticCx, _: ObjId) -> (i32, i32) {
    (5, 5)
}
