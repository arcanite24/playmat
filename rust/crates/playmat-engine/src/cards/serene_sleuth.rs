//! Serene Sleuth: "When Serene Sleuth enters, investigate. At the beginning of combat on your turn, investigate for
//! each goaded creature you control. Then each creature you control is no longer goaded."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "SereneSleuth.SereneSleuthEffect",
    never,
    Layer::Ability(no_abilities),
)
.args(&["filter"])
.on_start(clear_goaded)];

/// Clears all goad entries from creatures currently controlled by `cx.controller`.
fn clear_goaded(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let you = cx.controller;
    let yours: Vec<(ObjId, u32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == you && game.has_type(o, CardType::Creature))
        .map(|o| (o, game.obj(o).zcc))
        .collect();
    game.goaded.retain(|(o, z, _)| !yours.iter().any(|(y, yz)| y == o && yz == z));
    Some(Vec::new())
}

fn never(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    false
}

fn no_abilities(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    Vec::new()
}
