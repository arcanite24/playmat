//! Chaos Harlequin: "{R}: Exile the top card of your library. If that card is a land card, Chaos Harlequin gets
//! -4/-0 until end of turn. Otherwise, Chaos Harlequin gets +2/+0 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ChaosHarlequin.ChaosHarlequinEffect", apply)];

/// Exiles the top card of the controller's library and boosts the source based on whether it is a land card.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&card) = game.player(you).library.first() else {
        return Some(());
    };
    let is_land = game.has_type(card, CardType::Land);
    game.move_to(card, Zone::Exile);
    let power = if is_land { -4 } else { 2 };
    let (src, zcc) = cx.source;
    Arc::make_mut(&mut game.boosts).push(Boost {
        target: src,
        zcc,
        power,
        toughness: 0,
        until_end_of_turn: true,
        until_turn_of: None,
        noncreature_too: false,
        switch: false,
    });
    Some(())
}
