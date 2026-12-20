//! Hellkite Charger: "Whenever Hellkite Charger attacks, you may pay {5}{R}{R}. If you do, untap all attacking
//! creatures and after this phase, there is an additional combat phase."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("HellkiteCharger.HellkiteChargerEffect", apply)];

/// Optionally pays {5}{R}{R}; if paid, untaps all attacking creatures you control and adds an additional combat
/// phase after this phase.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !choose_use(game, d, you, "Pay {5}{R}{R}?")? {
        return Some(());
    }
    let cost = ManaCost::parse("{5}{R}{R}").ok()?;
    if !pay_mana(game, d, you, &cost) {
        return if d.stopped() { None } else { Some(()) };
    }
    let attackers: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            o.controller == you
                && !o.phased_out
                && game.has_type(p, CardType::Creature)
                && o.attacking.is_some()
        })
        .collect();
    for creature in attackers {
        untap_permanent(game, creature);
    }
    let active = game.active.unwrap_or(you);
    game.extra_phases.push((active, crate::state::Step::BeginCombat, None, false));
    Some(())
}
