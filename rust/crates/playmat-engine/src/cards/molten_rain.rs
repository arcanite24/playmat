//! Molten Rain: "Destroy target land. If that land was nonbasic, Molten Rain deals 2 damage to the land's controller."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MoltenRain.MoltenRainEffect", apply)];

/// Uses the destroyed land's last known basic status and controller; if nonbasic, deals 2 damage to that controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let target = cx.obj(0).or_else(|| {
        cx.item.targets.first().and_then(|ts| ts.first()).and_then(|t| {
            if let Target::Obj(o) = t {
                Some(*o)
            } else {
                None
            }
        })
    });
    let Some(land) = target else { return Some(()) };
    let zcc = cx
        .item
        .target_zcc
        .first()
        .and_then(|zs| zs.first())
        .copied()
        .unwrap_or_else(|| game.obj(land).zcc);
    let o = game.obj(land);
    let is_basic = if o.zone == Zone::Battlefield {
        game.has_supertype(land, "BASIC")
    } else {
        o.lki_def.as_ref().unwrap_or(&o.def).supertypes.iter().any(|s| s == "BASIC")
    };
    if is_basic {
        return Some(());
    }
    let ctrl = game
        .watch
        .left_battlefield
        .iter()
        .rev()
        .find(|l| l.id == land && (l.zcc == zcc || l.zcc + 1 == zcc))
        .map(|l| l.controller)
        .unwrap_or(o.controller);
    deal_damage(game, cx.source_id(), Target::Player(ctrl), 2, false);
    Some(())
}
