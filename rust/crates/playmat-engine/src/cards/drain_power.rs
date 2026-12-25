//! Drain Power: "Target player activates a mana ability of each land they control. Then that player loses all
//! unspent mana and you add the mana lost this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DrainPower.DrainPowerEffect", apply)];

fn pool_includes(pool: &Mana, cost: &ManaCost) -> bool {
    if pool.colorless < cost.colorless {
        return false;
    }
    let mut rem_colored = 0u32;
    for (&have, &need) in pool.colored.iter().zip(cost.colored.iter()) {
        if have < need {
            return false;
        }
        rem_colored += have - need;
    }
    rem_colored + (pool.colorless - cost.colorless) >= cost.generic
}

fn activatable_land_mana(game: &Game, target: Seat, id: ObjId) -> Vec<(usize, Mana)> {
    let o = game.obj(id);
    if o.zone != Zone::Battlefield || o.controller != target || o.phased_out || !game.has_type(id, CardType::Land) {
        return Vec::new();
    }
    let pool = &game.player(target).mana_pool;
    o.def
        .abilities
        .iter()
        .enumerate()
        .filter_map(|(i, a)| {
            let m = a.mana()?;
            if a.taps_source() && o.tapped {
                return None;
            }
            let payable = a.mana_costs().iter().all(|c| match c {
                CostDef::ManaCost { cost } => ManaCost::parse(cost).is_ok_and(|mc| pool_includes(pool, &mc)),
                _ => can_pay_cost(game, target, id, c),
            });
            payable.then_some((i, m))
        })
        .collect()
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else {
        return Some(());
    };
    let you = cx.controller();
    let rule = item_rule(game, cx.item);
    let mut ignored: Vec<ObjId> = Vec::new();
    let mut asked_once = false;
    loop {
        let lands: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| !ignored.contains(&id) && !activatable_land_mana(game, target, id).is_empty())
            .collect();
        if lands.is_empty() {
            break;
        }
        let land = if lands.len() > 1 || asked_once {
            asked_once = true;
            let chosen = choose_cards(game, d, target, &lands, &lands, 1, 1, &rule)?;
            let Some(&picked) = chosen.first() else {
                break;
            };
            picked
        } else {
            lands[0]
        };
        let mana_abs = activatable_land_mana(game, target, land);
        if mana_abs.is_empty() {
            ignored.push(land);
            continue;
        }
        let total = mana_abs.len();
        let mut activated = false;
        for (idx, (ab_i, mana)) in mana_abs.into_iter().enumerate() {
            let use_it = if idx + 1 >= total {
                true
            } else {
                let msg = format!(
                    "Activate mana ability of {}? (Choose \"no\" to activate next mana ability)",
                    log::object(game, land)
                );
                choose_use(game, d, target, &msg)?
            };
            if use_it {
                let unpaid = ManaCost::default();
                activate_mana(game, d, target, land, ab_i, mana, ManaKind::Other, &unpaid);
                if d.stopped() {
                    return None;
                }
                ignored.push(land);
                activated = true;
                break;
            }
        }
        if !activated {
            ignored.push(land);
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
