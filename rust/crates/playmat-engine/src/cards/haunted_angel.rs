//! Haunted Angel: "When Haunted Angel dies, exile Haunted Angel and each other player creates a 3/3 black Angel
//! creature token with flying."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("HauntedAngel.HauntedAngelEffect", apply).tokens(&["HauntedAngelToken"])];

/// Each player other than the controller creates a 3/3 black Angel creature token with flying.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let controller = cx.controller();
    let seats = game.seats();
    for i in 1..seats {
        let seat = (controller + i) % seats;
        if game.player(seat).lost {
            continue;
        }
        let effect = EffectDef::CreateTokenEffect {
            token: token.clone(),
            amount: Amount::Fixed(1),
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
        cx.run_as(game, d, &[effect], seat);
    }
    Some(())
}
