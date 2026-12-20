//! Muzzio, Visionary Architect: "{3}{U}, {T}: Look at the top X cards of your library, where X is the greatest mana
//! value among artifacts you control. You may reveal an artifact card from among them and put it onto the battlefield.
//! Put the rest on the bottom of your library in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MuzzioVisionaryArchitect.MuzzioVisionaryArchitectEffect", apply)];

/// Looks at the top X cards of the controller's library (where X is the greatest mana value among artifacts they
/// control), optionally puts an artifact card from among them onto the battlefield, and puts the rest on the bottom
/// in any order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let amount = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == you && game.has_type(o, CardType::Artifact))
        .map(|o| game.obj(o).def.mana_value())
        .max()
        .unwrap_or(0) as usize;
    let mut cards: Vec<ObjId> = game.player(you).library.iter().take(amount).copied().collect();
    if !cards.is_empty() {
        let artifacts: Vec<ObjId> = cards.iter().copied().filter(|&c| game.obj(c).is(CardType::Artifact)).collect();
        if !artifacts.is_empty() {
            let chosen = choose_cards(game, d, you, &cards, &artifacts, 0, 1, &item_rule(game, cx.item))?;
            if let Some(&card) = chosen.first() {
                cards.retain(|&c| c != card);
                put_onto_battlefield(game, d, card, you);
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    if !put_cards(game, d, you, &cards, crate::card::PutCards::BottomAny) {
        return None;
    }
    Some(())
}
