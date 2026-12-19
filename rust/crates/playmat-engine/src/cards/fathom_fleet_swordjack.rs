//! Fathom Fleet Swordjack: "Whenever Fathom Fleet Swordjack attacks, it deals damage to the player or planeswalker
//! it's attacking equal to the number of artifacts you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FathomFleetSwordjack.FathomFleetSwordjackEffect", apply)];

/// Deals damage equal to the number of artifacts the controller controls to the player or planeswalker being attacked.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let artifacts = game
        .battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == controller && game.has_type(id, CardType::Artifact))
        .count() as i32;
    if artifacts <= 0 {
        return Some(());
    }
    let attacker = game.obj(src);
    let defender = match (attacker.attacking_pw, attacker.attacking) {
        (Some((pw, zcc)), _) => {
            let po = game.obj(pw);
            (po.zone == Zone::Battlefield && po.zcc == zcc).then_some(Target::Obj(pw))
        }
        (None, Some(seat)) => Some(Target::Player(seat)),
        (None, None) => None,
    };
    if let Some(target) = defender {
        deal_damage(game, src, target, artifacts, false);
    }
    Some(())
}
