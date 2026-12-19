//! Shoal Serpent: "Defender. Landfall: Whenever a land you control enters, Shoal Serpent loses defender until end of
//! turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "ShoalSerpent.ShoalSerpentEffect",
    never,
    Layer::Ability(no_abilities),
)
.on_start(lose_defender)];

/// Records that the source loses defender until end of turn while it remains on the battlefield.
fn lose_defender(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    if game.obj(cx.source).zone == Zone::Battlefield {
        let turn = game.turn;
        let zcc = game.obj(cx.source).zcc;
        game.lost_until_eot.retain(|(_, _, _, t)| *t == turn);
        game.lost_until_eot.push((cx.source, zcc, AbilityDef::DefenderAbility, turn));
    }
    Some(Vec::new())
}

fn never(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    false
}

fn no_abilities(_: &Game, _: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    Vec::new()
}
