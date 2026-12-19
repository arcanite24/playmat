//! Sarkhan the Mad: "0: Reveal the top card of your library and put it into your hand. Sarkhan the Mad deals damage
//! to himself equal to that card's mana value."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("SarkhanTheMad.SarkhanTheMadRevealAndDrawEffect", apply)];

/// Reveals the top card of your library, puts it into your hand, and Sarkhan deals unpreventable damage to himself
/// equal to that card's mana value if still on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(&card) = game.player(you).library.first() else { return Some(()) };
    let mv = game.obj(card).def.mana_value() as i32;
    let zcc = game.obj(src).zcc;
    game.move_to(card, Zone::Hand);
    if cx.source_on_battlefield(game) {
        let prev = game.no_prevention_turn;
        game.no_prevention_turn = Some(game.turn);
        deal_damage(game, src, Target::Obj(src), mv, false);
        game.no_prevention_turn = prev;
    }
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc,
        paren: false,
        cards: vec![(card, Zone::Hand)],
    });
    Some(())
}
