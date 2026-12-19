//! Tayam, Luminous Enigma: "{3}, Remove three counters from among creatures you control: Mill three cards, then return
//! a permanent card with mana value 3 or less from your graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TayamLuminousEnigma.TayamLuminousEnigmaEffect", apply)];

/// Returns a permanent card with mana value 3 or less of your choice from your graveyard to the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let gy = game.player(you).graveyard.clone();
    let possible: Vec<ObjId> = gy
        .iter()
        .copied()
        .filter(|&c| {
            let is_permanent = game.has_type(c, CardType::Artifact)
                || game.has_type(c, CardType::Battle)
                || game.has_type(c, CardType::Creature)
                || game.has_type(c, CardType::Enchantment)
                || game.has_type(c, CardType::Land)
                || game.has_type(c, CardType::Planeswalker);
            is_permanent && game.obj(c).def.mana_value() <= 3
        })
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &gy, &possible, 1, 1, "")?;
    if let Some(&card) = chosen.first() {
        put_onto_battlefield(game, d, card, you);
    }
    Some(())
}
