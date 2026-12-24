//! Terastodon: "When Terastodon enters, you may destroy up to three target noncreature permanents. For each
//! permanent put into a graveyard this way, its controller creates a 3/3 green Elephant creature token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("Terastodon.TerastodonEffect", apply).tokens(&["ElephantToken"])];

/// Destroys each targeted noncreature permanent; for each one that ends up in a graveyard, its controller creates a
/// 3/3 green Elephant creature token.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut counts: Vec<(Seat, i32)> = Vec::new();
    for id in cx.objs(0) {
        if game.obj(id).zone != Zone::Battlefield {
            continue;
        }
        let ctrl = game.obj(id).controller;
        destroy(game, id);
        if game.obj(id).zone == Zone::Graveyard {
            if let Some(entry) = counts.iter_mut().find(|(s, _)| *s == ctrl) {
                entry.1 += 1;
            } else {
                counts.push((ctrl, 1));
            }
        }
    }
    if let Some(token) = cx.tokens.first() {
        for (ctrl, amount) in counts {
            let e = EffectDef::CreateTokenEffect {
                token: token.clone(),
                amount: crate::card::Amount::Fixed(amount),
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
            cx.run_as(game, d, &[e], ctrl);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
