//! Energy Vortex:
//! - "At the beginning of the chosen player's upkeep, Energy Vortex deals 3 damage to that player
//!   unless they pay {1} for each vortex counter on Energy Vortex."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("EnergyVortex.EnergyVortexCondition", is_chosen_players_upkeep),
    Handler::effect("EnergyVortex.EnergyVortexEffect", apply),
];

fn is_chosen_players_upkeep(game: &Game, _you: Seat, source: ObjId) -> bool {
    let chosen = game.obj(source).chosen_player.or_else(|| {
        game.obj(source)
            .marks
            .iter()
            .find_map(|m| m.strip_prefix("chosen_player:")?.parse::<Seat>().ok())
    });
    chosen.is_some() && game.active == chosen
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(active) = game.active else {
        return Some(());
    };
    let src = cx.source_id();
    let counters = game.obj(src).counter("vortex").max(0);
    let paid = if counters == 0 {
        true
    } else {
        let mana_cost = CostDef::ManaCost { cost: format!("{{{counters}}}") };
        if can_pay_cost(game, active, src, &mana_cost)
            && choose_use(game, d, active, &format!("Pay {{{counters}}}?"))?
        {
            pay_cost(game, d, active, src, &mana_cost)
        } else {
            false
        }
    };
    if d.stopped() {
        return None;
    }
    if !paid {
        deal_damage(game, src, Target::Player(active), 3, false);
    }
    Some(())
}
