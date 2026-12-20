//! Sudden Spoiling: "Until end of turn, creatures target player controls lose all abilities and have base power and
//! toughness 0/2."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "SuddenSpoiling.SuddenSpoilingEffect",
    affected,
    Layer::LoseAllAbilities,
)
.args(&["duration"])
.on_start(snapshot)
.and_layers(&[Layer::SetPt(set_0_2)])];

/// Records the target player first, then every creature that player controls as Sudden Spoiling resolves.
fn snapshot(game: &mut Game, _: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let Some(player) = cx.target_player(0) else {
        return Some(Vec::new());
    };
    let mut out = vec![(Target::Player(player), 0)];
    for &id in game.battlefield.iter() {
        let o = game.obj(id);
        if o.controller == player && game.has_type(id, CardType::Creature) {
            out.push((Target::Obj(id), o.zcc));
        }
    }
    Some(out)
}

/// Matches snapshot creatures still on the battlefield under the target player's control.
fn affected(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let Some(player) = cx.target_player(0) else {
        return false;
    };
    let o = game.obj(id);
    if o.zone != Zone::Battlefield || o.controller != player || !game.has_type(id, CardType::Creature) {
        return false;
    }
    cx.targets.iter().skip(1).any(|(t, zcc)| matches!(t, Target::Obj(obj) if *obj == id && o.zcc == *zcc))
}

/// Sets base power and toughness to 0/2 in Layer 7b.
fn set_0_2(_: &Game, _: &StaticCx, _: ObjId) -> (i32, i32) {
    (0, 2)
}
