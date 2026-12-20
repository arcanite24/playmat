//! Retribution: "Choose two target creatures an opponent controls. That player chooses and sacrifices one of those
//! creatures. Put a -1/-1 counter on the other."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Retribution.RetributionEffect", apply)];

/// The targeted creatures' controller chooses one to sacrifice (if more than one can be sacrificed), and the other
/// receives a -1/-1 counter.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut permanents: Vec<ObjId> =
        cx.objs(0).into_iter().filter(|&p| game.obj(p).zone == Zone::Battlefield).collect();
    let can_sac: Vec<ObjId> =
        permanents.iter().copied().filter(|&p| !game.obj(p).phased_out).collect();
    let to_sac = match can_sac.len() {
        0 => None,
        1 => Some(can_sac[0]),
        _ => {
            let ctrl = game.obj(can_sac[0]).controller;
            let rule = item_rule(game, cx.item);
            choose_cards(game, d, ctrl, &can_sac, &can_sac, 1, 1, &rule)?.first().copied()
        }
    };
    if let Some(sac_id) = to_sac {
        permanents.retain(|&p| p != sac_id);
        sacrifice(game, sac_id);
    }
    let you = cx.controller();
    for p in permanents {
        if game.obj(p).zone == Zone::Battlefield {
            add_counters_by(game, p, "-1/-1", 1, Some(you));
        }
    }
    Some(())
}
