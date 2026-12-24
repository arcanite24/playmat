//! March of Souls: "Destroy all creatures. They can't be regenerated. For each creature destroyed this way, its
//! controller creates a 1/1 white Spirit creature token with flying."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("MarchOfSouls.MarchOfSoulsEffect", apply).tokens(&["SpiritWhiteToken"])];

/// Destroys all active creatures without regeneration, then creates a 1/1 white Spirit token with flying for each
/// creature destroyed this way under that creature's controller's control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let creatures: Vec<(ObjId, Seat, u32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| !game.obj(id).phased_out && game.has_type(id, CardType::Creature))
        .map(|id| (id, game.obj(id).controller, game.obj(id).zcc))
        .collect();
    let mut counts = vec![0i32; game.seats()];
    for (id, ctrl, zcc) in creatures {
        if game.obj(id).zone != Zone::Battlefield || game.obj(id).zcc != zcc {
            continue;
        }
        destroy_with(game, id, false);
        if game.obj(id).zone != Zone::Battlefield || game.obj(id).zcc != zcc {
            counts[ctrl] += 1;
        }
    }
    for (seat, n) in counts.into_iter().enumerate() {
        if n > 0 {
            let e = EffectDef::CreateTokenEffect {
                token: token.clone(),
                amount: crate::card::Amount::Fixed(n),
                tapped_and_attacking: false,
                tapped: false,
                attacking: false,
                sacrifice_at_end_of_combat: false,
                sacrifice_at_next_end_step: false,
                haste_until_end_of_turn: false,
                also: None,
                additional_tokens: Vec::new(),
                attach_source: None,
            };
            cx.run_as(game, d, &[e], seat);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
