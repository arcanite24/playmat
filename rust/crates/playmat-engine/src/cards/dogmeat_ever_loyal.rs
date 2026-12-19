//! Dogmeat, Ever Loyal: "When Dogmeat enters, mill five cards, then return an Aura or Equipment card from your
//! graveyard to your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DogmeatEverLoyal.DogmeatEverLoyalEffect", apply)];

/// Lets the controller choose an Aura or Equipment card from their graveyard (not targeted) and return it to hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let gy = game.player(you).graveyard.clone();
    let possible: Vec<ObjId> = gy
        .iter()
        .copied()
        .filter(|c| game.has_subtype(*c, "Aura") || game.has_subtype(*c, "Equipment"))
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &possible, &possible, 1, 1, "Aura or Equipment card")?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Graveyard {
            game.move_to(card, Zone::Hand);
        }
    }
    Some(())
}
