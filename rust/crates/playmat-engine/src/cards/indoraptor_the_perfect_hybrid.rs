//! Indoraptor, the Perfect Hybrid:
//! "Bloodthirst X (This creature enters with X +1/+1 counters on it, where X is the damage dealt to your opponents
//! this turn.)
//! Menace
//! Enrage - Whenever Indoraptor, the Perfect Hybrid is dealt damage, choose an opponent at random. Indoraptor deals
//! damage equal to its power to that player unless they sacrifice a nontoken creature."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect(
        "IndoraptorThePerfectHybrid.IndoraptorThePerfectHybridBloodthirstEffect",
        apply_bloodthirst,
    ),
    Handler::effect("IndoraptorThePerfectHybrid.IndoraptorThePerfectHybridDamageEffect", apply_enrage),
];

/// Enters with X +1/+1 counters where X is the total damage dealt to opponents this turn.
fn apply_bloodthirst(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let amount: i32 = game
        .watch
        .damage
        .iter()
        .filter(|seen| matches!(seen.to, Target::Player(p) if p != controller))
        .map(|seen| seen.amount)
        .sum();
    if amount > 0 {
        add_entering_counters_by(game, cx.source_id(), "+1/+1", amount, Some(controller));
    }
    Some(())
}

/// Chooses an opponent at random; unless that player sacrifices a nontoken creature, this creature deals damage
/// equal to its power (using LKI if it left the battlefield) to that player.
fn apply_enrage(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let opps: Vec<Seat> = (0..game.seats()).filter(|s| *s != controller && !game.player(*s).lost).collect();
    if opps.is_empty() {
        return Some(());
    }
    let idx = if opps.len() > 1 { game.rng.next_int_bound(opps.len() as i32) as usize } else { 0 };
    let opp = opps[idx];

    let nontoken: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| {
            let o = game.obj(*id);
            o.controller == opp && !o.token && game.has_type(*id, CardType::Creature)
        })
        .collect();

    let mut sacrificed = false;
    if !nontoken.is_empty() && choose_use(game, d, opp, "Sacrifice a nontoken creature?")? {
        let rule = item_rule(game, cx.item);
        let chosen = choose_cards(game, d, opp, &nontoken, &nontoken, 1, 1, &rule)?;
        if let Some(&perm) = chosen.first() {
            if game.obj(perm).zone == Zone::Battlefield {
                sacrifice(game, perm);
                sacrificed = true;
            }
        }
    }

    if !sacrificed {
        let src = cx.source_id();
        let power = if cx.source_on_battlefield(game) {
            game.power_toughness(src).0
        } else {
            cx.item.lki_power.unwrap_or_else(|| game.power_toughness(src).0)
        };
        deal_damage(game, src, Target::Player(opp), power, false);
    }
    Some(())
}
