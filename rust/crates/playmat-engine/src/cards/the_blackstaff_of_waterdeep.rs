//! The Blackstaff of Waterdeep: "You may choose not to untap The Blackstaff of Waterdeep during your untap step.
//! Animate Walking Statue: {1}{U}, {T}: Another target nontoken artifact you control becomes a 4/4 artifact creature
//! for as long as The Blackstaff of Waterdeep remains tapped. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "TheBlackstaffOfWaterdeep.TheBlackstaffOfWaterdeepEffect",
    affects,
    Layer::CardType(types),
)
.and_layers(&[Layer::SetPt(pt)])
.on_start(point)
.lasting()];

/// Saves the animated target artifact and this source permanent, each with its zone-change count as the ability
/// resolves, so leaving and returning to the battlefield breaks the link.
fn point(game: &mut Game, _: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let mut out = Vec::new();
    if let Some((Target::Obj(target), _)) = cx.targets.first() {
        out.push((Target::Obj(*target), game.obj(*target).zcc));
        out.push((Target::Obj(cx.source), game.obj(cx.source).zcc));
    }
    Some(out)
}

/// Applies to the targeted artifact while it and the same tapped Blackstaff remain on the battlefield.
/// Note: `ResolvedStatic` is immutable during layer queries, so it does not discard on untap.
fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id)
        && game.obj(id).zone == Zone::Battlefield
        && cx.target_obj(game, 1).is_some_and(|s| game.obj(s).zone == Zone::Battlefield && game.obj(s).tapped)
}

/// Adds Artifact and Creature card types in Layer 4.
fn types(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Artifact, CardType::Creature]
}

/// Sets base power and toughness to 4/4 in Layer 7b.
fn pt(_: &Game, _: &StaticCx, _: ObjId) -> (i32, i32) {
    (4, 4)
}
