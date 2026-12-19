//! Herald of Amity: "When this creature enters, exile the top eight cards of your library. You may cast an Aura
//! spell from among them without paying its mana cost. Then put the rest on the bottom of your library in a random
//! order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HeraldOfAmity.HeraldOfAmityEffect", apply)];

/// Exiles the top eight cards of your library, optionally casts an Aura spell among them without paying its mana
/// cost, then puts the rest on the bottom of your library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().take(8).copied().collect();
    for c in &top {
        game.move_to(*c, Zone::Exile);
    }
    let mut exiled: Vec<ObjId> = top.into_iter().filter(|&c| game.obj(c).zone == Zone::Exile).collect();
    let auras: Vec<ObjId> = exiled.iter().copied().filter(|&c| game.has_subtype(c, "Aura")).collect();
    if !auras.is_empty() {
        let rule = item_rule(game, cx.item);
        let chosen = choose_cards(game, d, you, &auras, &auras, 0, 1, &rule)?;
        if let Some(&card) = chosen.first() {
            let cast = EffectDef::MayCastTargetCardEffect { any_mana: false, free: true, then_exile: false };
            cx.run_on(game, d, &[cast], vec![Target::Obj(card)]);
            if d.stopped() {
                return None;
            }
            exiled.retain(|&c| game.obj(c).zone == Zone::Exile);
        }
    }
    if !exiled.is_empty() && !put_cards(game, d, you, &exiled, crate::card::PutCards::BottomRandom) {
        return None;
    }
    Some(())
}
