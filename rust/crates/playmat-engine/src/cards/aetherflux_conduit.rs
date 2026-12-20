//! Aetherflux Conduit: "Whenever you cast a spell, you get an amount of {E} equal to the amount of mana spent to cast
//! that spell. {T}, Pay fifty {E}: Draw seven cards. You may cast any number of spells from your hand without paying
//! their mana costs."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("AetherfluxConduit.AetherfluxConduitManaEffect", gain_energy),
    Handler::effect("AetherfluxConduit.AetherfluxConduitCastEffect", cast_from_hand),
];

/// Grants energy equal to the amount of mana spent to cast the triggering spell.
fn gain_energy(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.item.cast_spell else { return Some(()) };
    let amount = game.obj(spell).mana_spent as i32;
    if amount > 0 {
        add_energy(game, cx.controller(), amount);
    }
    Some(())
}

/// Lets you cast any number of nonland spells from your hand without paying their mana costs.
fn cast_from_hand(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    loop {
        let hand = game.player(you).hand.clone();
        let castable: Vec<ObjId> = hand
            .iter()
            .copied()
            .filter(|&c| {
                !game.has_type(c, CardType::Land)
                    || game.obj(c).def.back.as_ref().is_some_and(|b| !b.is(CardType::Land))
            })
            .collect();
        if castable.is_empty() {
            break;
        }
        let rule = item_rule(game, cx.item);
        let picked = choose_cards(game, d, you, &castable, &castable, 0, 1, &rule)?;
        let Some(&card) = picked.first() else { break };
        if !cast_free_face(game, d, you, card) {
            break;
        }
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
