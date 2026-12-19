//! Grave Endeavor: "Roll two d10 and choose one result. Return a creature card from your graveyard to the battlefield
//! with a number of +1/+1 counters on it equal to that result. Then each opponent loses X life and you gain X life,
//! where X is the other result."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GraveEndeavor.GraveEndeavorEffect", apply)];

/// Rolls two d10, chooses which result sets the +1/+1 counters, returns a creature card from graveyard with those
/// counters, then each opponent loses and you gain life equal to the other result.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let r0 = game.rng.next_int_bound(10) + 1;
    let r1 = game.rng.next_int_bound(10) + 1;
    let best = r0.max(r1);
    let sources = game.trigger_sources();
    let fired = game.triggers(sources, |_, _, seat, t| match t {
        Trigger::OneOrMoreDiceRolled { who } => Game::whose(who, seat, you),
        _ => false,
    });
    for mut t in fired {
        t.x = best;
        game.pending.push(t);
    }
    let msg = "Choose a number of +1/+1 counters to put on the creature you return";
    let (first, second) = if r0 != r1 && choose_use(game, d, you, msg)? { (r0, r1) } else { (r1, r0) };
    let creatures: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Creature))
        .collect();
    if !creatures.is_empty() {
        let chosen = choose_cards(game, d, you, &creatures, &creatures, 1, 1, "creature card in your graveyard")?;
        if let Some(&card) = chosen.first() {
            if game.obj(card).zone == Zone::Graveyard {
                let zcc = game.obj(card).zcc;
                if first > 0 {
                    game.enter_counters.push((card, zcc, first));
                }
                put_onto_battlefield(game, d, card, you);
                game.enter_counters.retain(|(o, z, _)| !(*o == card && *z == zcc));
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    let opps: Vec<Seat> = game.opponents_of(you);
    for opp in opps {
        lose_life(game, opp, second);
    }
    gain_life(game, you, second);
    Some(())
}
