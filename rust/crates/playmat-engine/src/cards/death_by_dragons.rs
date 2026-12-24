//! Death by Dragons: "Each player other than target player creates a 5/5 red Dragon creature token with flying."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("DeathByDragons.DeathByDragonsEffect", apply).tokens(&["Dragon55Token"])];

/// Each non-lost player in turn order starting from the controller, except the target player, creates a 5/5 red
/// Dragon creature token with flying.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let token = cx.tokens.first()?;
    let you = cx.controller();
    let excluded = cx.player(0);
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
    let n = game.seats();
    for i in 0..n {
        let p = (you + i) % n;
        if !game.player(p).lost && Some(p) != excluded {
            cx.run_as(game, d, std::slice::from_ref(&e), p);
        }
    }
    Some(())
}
