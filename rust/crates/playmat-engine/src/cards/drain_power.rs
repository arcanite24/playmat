//! Drain Power: "Target player activates a mana ability of each land they control. Then that player loses all
//! unspent mana and you add the mana lost this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DrainPower.DrainPowerEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else {
        return Some(());
    };
    let you = cx.controller();
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.controller == target && !o.tapped && game.has_type(id, CardType::Land)
        })
        .collect();
    for land in lands {
        if game.obj(land).zone != Zone::Battlefield || game.obj(land).tapped {
            continue;
        }
        let ab = game
            .obj(land)
            .def
            .abilities
            .iter()
            .enumerate()
            .find_map(|(i, a)| a.mana().map(|m| (i, m, a.taps_source())));
        if let Some((i, mana, taps)) = ab {
            if !taps {
                continue;
            }
            let unpaid = ManaCost::default();
            activate_mana(game, d, target, land, i, mana, ManaKind::Other, &unpaid);
            if d.stopped() {
                return None;
            }
        }
    }
    let drained = game.player(target).mana_pool;
    let drained_eot = game.player(target).eot_mana;
    let cond = {
        let p = game.player_mut(target);
        p.mana_pool = Mana::default();
        p.eot_mana = Mana::default();
        p.mana_stock = Mana::default();
        std::mem::take(&mut p.conditional_pool)
    };
    if target != you || drained.total() > 0 || !cond.is_empty() {
        let me = game.player_mut(you);
        for c in 0..5 {
            me.mana_pool.colored[c] += drained.colored[c];
            me.eot_mana.colored[c] += drained_eot.colored[c];
        }
        me.mana_pool.colorless += drained.colorless;
        me.eot_mana.colorless += drained_eot.colorless;
        me.conditional_pool.extend(cond);
    }
    Some(())
}
