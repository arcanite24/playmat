//! Font of Magic: "Instant and sorcery spells you cast cost {1} less to cast for each time you've cast a commander
//! from the command zone this game."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::cost("FontOfMagic.FontOfMagicEffect", CostKind::Reduce, applies, reduce)];

/// Applies to instant and sorcery spells cast by Font of Magic's controller.
fn applies(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && of.ability.is_none()
        && of.seat == cx.controller
        && (of.face.is(CardType::Instant) || of.face.is(CardType::Sorcery))
}

/// Reduces the generic mana cost by the total number of times the controller has cast a commander this game.
fn reduce(game: &Game, cx: &StaticCx, _of: &CostCx, cost: &mut ManaCost) {
    let casts: u32 = game.player(cx.controller).commander_casts.iter().map(|(_, n)| *n).sum();
    cost.generic = cost.generic.saturating_sub(casts);
}
