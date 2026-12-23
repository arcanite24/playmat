//! Portal Manipulator: "When Portal Manipulator enters the battlefield during the declare attackers step, choose
//! target player and any number of target attacking creatures their opponents control. Those creatures are now
//! attacking that player."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PortalManipulator.PortalManipulatorEffect", apply),
    Handler::predicate("PortalManipulator.PortalManipulatorPredicate", opp_of_target_player),
];

fn opp_of_target_player(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let Some(Target::Player(p)) = game.chosen_before.first() else {
        return false;
    };
    game.obj(id).controller != *p
}

/// Redirects the targeted attacking creatures so they are now attacking the targeted player.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(new_defender) = cx.player(0) else { return Some(()) };
    let attackers: Vec<ObjId> = cx
        .objs(1)
        .into_iter()
        .filter(|id| game.obj(*id).zone == Zone::Battlefield && game.obj(*id).attacking.is_some())
        .collect();
    if attackers.is_empty() {
        return Some(());
    }
    for id in attackers {
        let o = game.obj_mut(id);
        o.attacking = Some(new_defender);
        o.attacking_pw = None;
    }
    Some(())
}
