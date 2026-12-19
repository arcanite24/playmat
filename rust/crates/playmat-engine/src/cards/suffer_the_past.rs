//! Suffer the Past: "Exile X target cards from target player's graveyard. For each card exiled this way, that player
//! loses 1 life and you gain 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SufferThePast.SufferThePastEffect", apply)];

/// Exiles up to min(target player's graveyard size, X) cards from opponents' graveyards (matching XMage's
/// `TargetCardInOpponentsGraveyard`), then the controller gains that much life and the target player loses that much
/// life.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else {
        return Some(());
    };
    let num = game.player(target_player).graveyard.len().min(cx.item.x.max(0) as usize);
    if num < 1 {
        return Some(());
    }
    let possible: Vec<ObjId> = game
        .opponents_of(you)
        .into_iter()
        .flat_map(|p| game.player(p).graveyard.iter().copied())
        .collect();
    if possible.len() < num {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &possible, &possible, num, num, "card from target player's graveyard")?;
    let mut exiled = 0i32;
    for card in chosen {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            exiled += 1;
        }
    }
    gain_life(game, you, exiled);
    lose_life(game, target_player, exiled);
    Some(())
}
