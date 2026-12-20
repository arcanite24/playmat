//! Chain of Vapor: "Return target nonland permanent to its owner's hand. Then that permanent's controller may
//! sacrifice a land of their choice. If the player does, they may copy this spell and may choose a new target
//! for that copy."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ChainOfVapor.ChainOfVaporEffect", apply)];

/// Bounces target nonland permanent, then lets its controller sacrifice a land to copy the spell with a new target.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(permanent) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(permanent).zone != Zone::Battlefield {
        return Some(());
    }
    let player = game.obj(permanent).controller;
    game.move_to(permanent, Zone::Hand);
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == player && !game.obj(id).phased_out && game.has_type(id, CardType::Land))
        .collect();
    if lands.is_empty() {
        return Some(());
    }
    let msg = format!("Choose a land to sacrifice (to be able to copy {})", game.obj(cx.source_id()).name());
    game.set_card_prompt(&msg, &lands);
    let picked = choose_cards(game, d, player, &lands, &lands, 0, 1, &msg);
    game.card_prompt = None;
    let picked = picked?;
    if let Some(&land) = picked.first() {
        sacrifice(game, land);
        if game.obj(land).zone != Zone::Battlefield && choose_use(game, d, player, "Copy the spell?")? {
            let original = game
                .stack
                .iter()
                .find(|i| i.card == cx.source_id() && i.ability.is_none() && i.delayed.is_none())
                .cloned()
                .unwrap_or_else(|| cx.item.clone());
            copy_spell_with(game, d, &original, player, true, false)?;
        }
    }
    Some(())
}
