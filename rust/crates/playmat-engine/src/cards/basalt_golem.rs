//! Basalt Golem: "Whenever Basalt Golem becomes blocked by a creature, that creature's controller sacrifices it at end
//! of combat. If the player does, they create a 0/2 colorless Wall artifact creature token with defender."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("BasaltGolem.BasaltGolemEffect", apply).tokens(&["BasaltGolemToken"])];

/// Sacrifices the blocking creature; if it leaves the battlefield, its controller creates a BasaltGolemToken.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let controller = game.obj(creature).controller;
    sacrifice(game, creature);
    if game.obj(creature).zone != Zone::Battlefield {
        let Some(token) = cx.tokens.first() else { return Some(()) };
        let eff = EffectDef::CreateTokenEffect {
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
        cx.run_as(game, d, &[eff], controller);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
