//! Tamiyo, Inquisitive Student // Tamiyo, Seasoned Scholar: "-3: Return target instant or sorcery card from your
//! graveyard to your hand. If it's a green card, add one mana of any color."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("TamiyoInquisitiveStudent.TamiyoSeasonedScholarMinus3Effect", apply)];

/// Returns the targeted instant or sorcery card from your graveyard to your hand; if it is green, adds one mana of
/// any color.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let is_green = game.colors(card).contains(&Color::G);
    game.move_to(card, Zone::Hand);
    if is_green {
        cx.run(game, d, &[EffectDef::AddManaOfAnyColorEffect { amount: 1 }]);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
