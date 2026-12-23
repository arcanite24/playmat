//! Shimian Specter: "Whenever Shimian Specter deals combat damage to a player, that player reveals their hand. You
//! choose a nonland card from it. Search that player's graveyard, hand, and library for all cards with the same name
//! as that card and exile them. Then that player shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShimianSpecter.ShimianSpecterEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let hand = game.player(target_player).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    if log::kept(game) {
        let names: Vec<String> = hand.iter().map(|&c| game.obj(c).name().to_string()).collect();
        log::inform(game, format!("{} reveals hand: {}", log::player(target_player), names.join(", ")));
    }
    let nonlands: Vec<ObjId> = hand.iter().copied().filter(|&c| !game.has_type(c, CardType::Land)).collect();
    if nonlands.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &hand, &nonlands, 1, 1, "nonland card")?;
    let Some(&picked) = chosen.first() else {
        return Some(());
    };
    let card_name = game.obj(picked).name().to_string();
    let mut to_exile: Vec<ObjId> = Vec::new();
    for &c in &game.player(target_player).hand {
        if game.obj(c).name() == card_name {
            to_exile.push(c);
        }
    }
    for &c in &game.player(target_player).graveyard {
        if game.obj(c).name() == card_name {
            to_exile.push(c);
        }
    }
    if !cards::cant_search_library(game, you, target_player, cx.source_id()) {
        for &c in &game.player(target_player).library {
            if game.obj(c).name() == card_name {
                to_exile.push(c);
            }
        }
    }
    for c in to_exile {
        game.move_to(c, Zone::Exile);
    }
    let mut library = game.player(target_player).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(target_player).library = library;
    Some(())
}
