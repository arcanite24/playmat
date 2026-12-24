//! Rampage of the Clans: "Destroy all artifacts and enchantments. For each permanent destroyed this way, its
//! controller creates a 3/3 green Centaur creature token."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("RampageOfTheClans.RampageOfTheClansEffect", apply).tokens(&["CentaurToken"]),
];

/// Destroys every artifact and enchantment on the battlefield (allowing regeneration). For each permanent actually
/// destroyed, its controller creates a 3/3 green Centaur creature token.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let targets: Vec<(ObjId, u32, Seat)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.has_type(p, CardType::Artifact) || game.has_type(p, CardType::Enchantment))
        .map(|p| {
            let o = game.obj(p);
            (p, o.zcc, o.controller)
        })
        .collect();
    let mut destroyed = vec![0i32; game.seats()];
    for (p, zcc, ctrl) in targets {
        if game.obj(p).zone == Zone::Battlefield && game.obj(p).zcc == zcc {
            destroy_with(game, p, true);
            if game.obj(p).zone != Zone::Battlefield || game.obj(p).zcc != zcc {
                destroyed[ctrl] += 1;
            }
        }
    }
    let Some(token) = cx.tokens.first() else { return Some(()) };
    for (seat, n) in destroyed.into_iter().enumerate() {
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
        }
    }
    Some(())
}
