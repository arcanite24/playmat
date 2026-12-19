//! Anikthea, Hand of Erebos: "Whenever Anikthea enters the battlefield or attacks, exile up to one target non-Aura
//! enchantment card from your graveyard. Create a token that's a copy of that card, except it's a 3/3 black Zombie
//! creature in addition to its other types."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AniktheaHandOfErebos.AniktheaHandOfErebosEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    game.move_to(card, Zone::Exile);
    token_copy_modified(game, d, card, cx.controller(), 1, &|def| {
        if !def.types.contains(&CardType::Creature) {
            def.types.push(CardType::Creature);
        }
        if !def.subtypes.iter().any(|s| s == "Zombie") {
            def.subtypes.push("Zombie".into());
        }
        def.colors = vec![Color::B];
        def.remove_pt_cda();
        def.power = 3;
        def.toughness = 3;
    });
    if d.stopped() {
        return None;
    }
    Some(())
}
