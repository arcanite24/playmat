//! Great Oak Guardian: "When Great Oak Guardian enters, creatures target player controls get +2/+2 until end of
//! turn. Untap them."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous("GreatOakGuardian.GreatOakGuardianEffect", affects, Layer::ModifyPt(modify_pt))
        .on_start(on_start),
    Handler::effect("GreatOakGuardian.GreatOakGuardianUntapEffect", untap_them),
];

fn on_start(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let Some(p) = cx.target_player(0) else {
        return Some(Vec::new());
    };
    let creatures = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == p && game.has_type(id, CardType::Creature))
        .map(|id| (Target::Obj(id), game.obj(id).zcc))
        .collect();
    Some(creatures)
}

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield
        && cx
            .targets
            .iter()
            .any(|(t, zcc)| matches!(t, Target::Obj(o) if *o == id && game.obj(*o).zcc == *zcc))
}

fn modify_pt(_game: &Game, _cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (2, 2)
}

/// XMage's GreatOakGuardianUntapEffect untaps creatures the controller controls (not the target player).
fn untap_them(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let ids: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.has_type(id, CardType::Creature))
        .collect();
    for id in ids {
        untap(game.obj_mut(id));
    }
    Some(())
}
