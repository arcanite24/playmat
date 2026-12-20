//! Khalni Gem: "When Khalni Gem enters, return two lands you control to their owner's hand. {T}: Add two mana of any
//! one color."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KhalniGem.KhalniGemReturnToHandTargetEffect", apply)];

/// Returns up to two (exactly two if available) lands the controller controls to their owners' hands.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == you && game.has_type(o, CardType::Land))
        .collect();
    if lands.is_empty() {
        return Some(());
    }
    let amount = lands.len().min(2);
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &lands, &lands, amount, amount, &rule)?;
    for land in chosen {
        if game.obj(land).zone == Zone::Battlefield {
            game.move_to(land, Zone::Hand);
        }
    }
    Some(())
}
