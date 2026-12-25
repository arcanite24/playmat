//! Lobotomy: "Target player reveals their hand, then you choose a card other than a basic land card from it. Search
//! that player's graveyard, hand, and library for all cards with the same name as the chosen card and exile them.
//! Then that player shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Lobotomy.LobotomyEffect", apply)];

fn is_basic_land(game: &Game, id: ObjId) -> bool {
    let def = &game.obj(id).def;
    def.is(CardType::Land) && def.supertypes.iter().any(|s| s.eq_ignore_ascii_case("BASIC"))
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(target) = cx.player(0) else { return Some(()) };
    let hand = game.player(target).hand.clone();
    if log::kept(game) && !hand.is_empty() {
        let names = hand.iter().map(|&c| log::object(game, c)).collect::<Vec<_>>().join(", ");
        log::inform(game, format!("{} reveals {}", log::player(target), names));
    }
    let eligible: Vec<ObjId> = hand.iter().copied().filter(|&c| !is_basic_land(game, c)).collect();
    let chosen_name = if eligible.is_empty() {
        None
    } else {
        let picked = choose_cards_rounds_rule(game, d, you, &eligible, 1, 1, "search")?;
        picked.first().map(|&c| game.obj(c).def.name.clone()).filter(|n| !n.is_empty())
    };
    let Some(name) = chosen_name.as_deref() else {
        return Some(());
    };
    let gy_match: Vec<ObjId> = game
        .player(target)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.obj(c).def.name.eq_ignore_ascii_case(name))
        .collect();
    if !gy_match.is_empty() {
        let gy_count = gy_match.len();
        for card in choose_cards_rounds_rule(game, d, you, &gy_match, gy_count, gy_count, "search")? {
            game.move_to(card, Zone::Exile);
        }
    }
    let h_match: Vec<ObjId> = game
        .player(target)
        .hand
        .iter()
        .copied()
        .filter(|&c| game.obj(c).def.name.eq_ignore_ascii_case(name))
        .collect();
    if !h_match.is_empty() {
        for card in choose_cards_rounds(game, d, you, &h_match, 0, h_match.len())? {
            game.move_to(card, Zone::Exile);
        }
    }
    let lib_match: Vec<ObjId> = if cards::cant_search_library(game, you, target, src) {
        Vec::new()
    } else {
        let limit = cards::search_limit(game, you, target);
        let lib = &game.player(target).library;
        let len = limit.map_or(lib.len(), |n| n.min(lib.len()));
        lib[..len].iter().copied().filter(|&c| game.obj(c).def.name.eq_ignore_ascii_case(name)).collect()
    };
    if !lib_match.is_empty() {
        for card in choose_cards_rounds(game, d, you, &lib_match, 0, lib_match.len())? {
            game.move_to(card, Zone::Exile);
        }
    }
    let mut lib = std::mem::take(&mut game.player_mut(target).library);
    game.rng.shuffle(&mut lib);
    game.player_mut(target).library = lib;
    Some(())
}
