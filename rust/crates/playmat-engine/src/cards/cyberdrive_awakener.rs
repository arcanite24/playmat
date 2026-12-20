//! Cyberdrive Awakener: "Flying. Other artifact creatures you control have flying. When Cyberdrive Awakener enters
//! the battlefield, until end of turn, each noncreature artifact you control becomes an artifact creature with base
//! power and toughness 4/4."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "CyberdriveAwakener.CyberdriveAwakenerEffect",
    in_snapshot,
    Layer::CardType(artifact_creature),
)
.on_start(snapshot)
.and_layers(&[Layer::SetPt(four_four)])];

/// Captures each noncreature artifact you control as the ability resolves.
fn snapshot(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let out = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            game.obj(p).controller == cx.controller
                && game.has_type(p, CardType::Artifact)
                && !game.has_type(p, CardType::Creature)
        })
        .map(|p| (Target::Obj(p), game.obj(p).zcc))
        .collect();
    Some(out)
}

/// Matches permanents recorded when the effect resolved while they remain the same battlefield objects.
fn in_snapshot(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let zcc = game.obj(id).zcc;
    game.obj(id).zone == Zone::Battlefield && cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && *z == zcc)
}

/// Adds Artifact and Creature card types in Layer 4.
fn artifact_creature(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Artifact, CardType::Creature]
}

/// Sets base power and toughness to 4/4 in Layer 7b.
fn four_four(_: &Game, _: &StaticCx, _: ObjId) -> (i32, i32) {
    (4, 4)
}
