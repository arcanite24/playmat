//! Unbreathing Horde: "Unbreathing Horde enters with a +1/+1 counter on it for each other Zombie you control and
//! each Zombie card in your graveyard. If Unbreathing Horde would be dealt damage, prevent that damage and remove a
//! +1/+1 counter from it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UnbreathingHorde.UnbreathingHordeEntersEffect", apply)];

/// Adds entering +1/+1 counters equal to the number of other Zombie creatures you control plus Zombie creature cards
/// in your graveyard.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let bf_count = game
        .battlefield
        .iter()
        .filter(|&&p| {
            p != src
                && game.obj(p).controller == you
                && game.has_type(p, CardType::Creature)
                && game.has_subtype(p, "Zombie")
        })
        .count() as i32;
    let gy_count = game
        .player(you)
        .graveyard
        .iter()
        .filter(|&&c| game.has_type(c, CardType::Creature) && game.has_subtype(c, "Zombie"))
        .count() as i32;
    let amount = bf_count + gy_count;
    if amount > 0 {
        add_entering_counters_by(game, src, "+1/+1", amount, Some(you));
    }
    Some(())
}
