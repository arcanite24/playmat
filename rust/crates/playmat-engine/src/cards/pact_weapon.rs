//! Pact Weapon: "Whenever equipped creature attacks, draw a card and reveal it. The creature gets +X/+X until end of
//! turn and you lose X life, where X is that card's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PactWeapon.PactWeaponEffect", apply)];

/// Draws a card and reveals it; if a card was actually drawn, boosts the equipped creature by +X/+X until end of turn
/// and makes the controller lose X life, where X is that card's mana value.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let attached = if cx.source_on_battlefield(game) {
        game.obj(src).attached_to
    } else {
        game.obj(src).lki_attached_to
    };
    let Some((attached, att_zcc)) = attached else { return Some(()) };
    if game.obj(attached).zone != Zone::Battlefield || game.obj(attached).zcc != att_zcc {
        return Some(());
    }
    let top = game.player(you).library.first().copied();
    let drawn_before = game.player(you).drawn;
    draw(game, you, 1);
    if game.player(you).drawn != drawn_before.saturating_add(1) {
        return Some(());
    }
    let Some(card) = top else { return Some(()) };
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc,
        paren: false,
        cards: vec![(card, Zone::Hand)],
    });
    let mv = game.obj(card).def.mana_value() as i32;
    if mv == 0 {
        return Some(());
    }
    boost(game, attached, mv, mv, Duration::EndOfTurn);
    lose_life_by(game, you, mv, Some(src), false);
    Some(())
}
