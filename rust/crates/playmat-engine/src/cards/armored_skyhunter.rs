//! Armored Skyhunter: "Whenever Armored Skyhunter attacks, look at the top six cards of your library. You may put an Aura
//! or Equipment card from among them onto the battlefield. If an Equipment is put onto the battlefield this way, you may
//! attach it to a creature you control. Put the rest of those cards on the bottom of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ArmoredSkyhunter.ArmoredSkyhunterEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let mut cards: Vec<ObjId> = game.player(controller).library.iter().copied().take(6).collect();
    if !cards.is_empty() {
        game.looked_at.push(crate::state::LookedAt {
            viewer: controller,
            source: cx.source_id(),
            zcc: cx.source.1,
            bare: false,
            cards: cards.clone(),
        });
    }
    let possible: Vec<ObjId> = cards
        .iter()
        .copied()
        .filter(|c| game.has_subtype(*c, "Aura") || game.has_subtype(*c, "Equipment"))
        .collect();
    game.set_card_prompt("Select card (Aura or Equipment)", &cards);
    let chosen = choose_cards(game, d, controller, &cards, &possible, 0, 1, "");
    game.card_prompt = None;
    let chosen = chosen?;
    let Some(&card) = chosen.first() else {
        put_on_library(game, d, controller, &cards, false, false);
        return Some(());
    };
    put_onto_battlefield(game, d, card, controller);
    if d.stopped() {
        return None;
    }
    cards.retain(|c| game.obj(*c).zone == Zone::Library);
    if game.obj(card).zone == Zone::Battlefield && game.has_subtype(card, "Equipment") {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|p| {
                game.obj(*p).controller == controller && !game.obj(*p).phased_out && game.has_type(*p, CardType::Creature)
            })
            .collect();
        let picked = choose_cards(game, d, controller, &creatures, &creatures, 0, 1, "")?;
        if let Some(&to) = picked.first().filter(|&&to| {
            game.obj(to).zone == Zone::Battlefield
                && game.obj(card).zone == Zone::Battlefield
                && !game.protected_from(to, card)
        }) {
            let zcc = game.obj(to).zcc;
            game.attach_to(card, to, zcc);
        }
    }
    put_on_library(game, d, controller, &cards, false, false);
    Some(())
}
