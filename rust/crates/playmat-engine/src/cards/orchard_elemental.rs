//! Orchard Elemental: "Council's dilemma - When Orchard Elemental enters, starting with you, each player votes for
//! sprout or harvest. Put two +1/+1 counters on Orchard Elemental for each sprout vote. You gain 3 life for each
//! harvest vote."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("OrchardElemental.OrchardElementalEffect", apply)];

const SPROUT: &str = "Sprout (two +1/+1 counters)";
const HARVEST: &str = "Harvest (3 life)";

/// Runs the sprout/harvest vote starting with the controller via `choose_use`, then adds two +1/+1 counters per
/// sprout vote (if still on the battlefield) and gains 3 life per harvest vote.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut sprout = 0i32;
    let mut harvest = 0i32;
    for offset in 0..seats {
        let voter = (you + offset) % seats;
        if game.player(voter).lost {
            continue;
        }
        let vote_sprout = choose_use(game, d, voter, &format!("Vote, step {} of {}", offset + 1, seats))?;
        let pick = if vote_sprout { SPROUT } else { HARVEST };
        if log::kept(game) {
            log::inform(game, format!("{} votes for {}", log::player(voter), pick));
        }
        if vote_sprout {
            sprout += 1;
        } else {
            harvest += 1;
        }
    }
    if sprout > 0 && cx.source_on_battlefield(game) {
        add_counters_by(game, cx.source_id(), "+1/+1", 2 * sprout, Some(you));
    }
    if harvest > 0 && !game.player(you).lost {
        gain_life(game, you, 3 * harvest);
    }
    Some(())
}
