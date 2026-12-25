//! Death Tyrant: "Menace. Negative Energy Cone - Whenever an attacking creature you control or a blocking creature
//! an opponent controls dies, create a 2/2 black Zombie creature token. {5}{B}: Return Death Tyrant from your
//! graveyard to the battlefield tapped."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "DeathTyrant.DeathTyrantTriggeredAbility",
    "new DiesCreatureTriggeredAbility(new CreateTokenEffect(new ZombieToken()), false, StaticFilters.FILTER_PERMANENT_A_CREATURE, true)",
    attacking_yours_or_blocking_opponents,
)];

fn in_combat_step(game: &Game) -> bool {
    matches!(
        game.step,
        Some(
            Step::DeclareAttackers
                | Step::DeclareBlockers
                | Step::FirstStrikeDamage
                | Step::CombatDamage
                | Step::EndCombat
        )
    )
}

fn attacking_yours_or_blocking_opponents(game: &Game, item: &StackItem) -> bool {
    let same = |r: &StackItem| r.card == item.card && r.ability == item.ability;
    if game.checking_item.as_ref().is_some_and(same) || game.resolving_item.as_ref().is_some_and(same) {
        return true;
    }
    if !in_combat_step(game) {
        return false;
    }
    let Some((died, died_ctrl)) = item.died else {
        return false;
    };
    let zcc = game.obj(died).zcc;
    let prev_zcc = zcc.saturating_sub(1);
    if died_ctrl == item.controller {
        game.watch
            .attacked_players
            .iter()
            .any(|&(id, z, _)| id == died && (z == prev_zcc || z == zcc))
            || game.obj(died).attacking.is_some()
            || game.obj(died).attacking_pw.is_some()
    } else {
        game.watch
            .blocked
            .iter()
            .any(|&(id, z)| id == died && (z == prev_zcc || z == zcc))
            || !game.obj(died).blocking.is_empty()
    }
}
