//! Amphin Mutineer: "When Amphin Mutineer enters, exile up to one target non-Salamander creature. That creature's
//! controller creates a 4/3 blue Salamander Warrior creature token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("AmphinMutineer.AmphinMutineerEffect", apply).tokens(&["SalamanderWarriorToken"])];

/// Exile the target permanent if it is still on the battlefield; its controller creates a Salamander Warrior token.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let token_controller = game.obj(perm).controller;
    game.move_to(perm, Zone::Exile);
    if let Some(token) = cx.tokens.first() {
        let e = EffectDef::CreateTokenEffect {
            token: token.clone(),
            amount: crate::card::Amount::Fixed(1),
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
        cx.run_as(game, d, &[e], token_controller);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
