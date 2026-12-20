//! Hawkeye, Trick Shot: "Whenever Hawkeye or another Hero you control enters, it deals damage equal to the number of
//! Heroes you control to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HawkeyeTrickShot.HawkeyeTrickShotEffect", apply)];

/// The entering Hero deals damage equal to the number of Heroes you control to any target.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let hero = cx.item.entering.unwrap_or_else(|| cx.source_id());
    let controller = cx.controller();
    let amount = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| {
            let o = game.obj(*id);
            !o.phased_out && o.controller == controller && game.has_subtype(*id, "Hero")
        })
        .count() as i32;
    if amount == 0 {
        return Some(());
    }
    let Some(target) = cx.target(0) else { return Some(()) };
    match target {
        Target::Obj(o) if game.obj(o).zone == Zone::Battlefield => {
            deal_damage(game, hero, Target::Obj(o), amount, false);
        }
        Target::Player(p) => {
            deal_damage(game, hero, Target::Player(p), amount, false);
        }
        _ => {}
    }
    Some(())
}
