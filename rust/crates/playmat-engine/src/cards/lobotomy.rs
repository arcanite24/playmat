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
        let picked = choose_cards(
            game,
            d,
            you,
            &hand,
            &eligible,
            1,
            1,
            "a card other than a basic land card",
        )?;
        picked.first().map(|&c| game.obj(c).def.name.clone()).filter(|n| !n.is_empty())
    };
    let mut to_exile: Vec<ObjId> = Vec::new();
    if let Some(name) = chosen_name.as_deref() {
        let gy = game.player(target).graveyard.clone();
        let gy_match: Vec<ObjId> =
            gy.iter().copied().filter(|&c| game.obj(c).def.name.eq_ignore_ascii_case(name)).collect();
        if !gy_match.is_empty() {
            to_exile.extend(choose_cards(
                game,
                d,
                you,
                &gy,
                &gy_match,
                0,
                gy_match.len(),
                "cards with that name in graveyard",
            )?);
        }
        let h = game.player(target).hand.clone();
        let h_match: Vec<ObjId> =
            h.iter().copied().filter(|&c| game.obj(c).def.name.eq_ignore_ascii_case(name)).collect();
        if !h_match.is_empty() {
            to_exile.extend(choose_cards(
                game,
                d,
                you,
                &h,
                &h_match,
                0,
                h_match.len(),
                "cards with that name in hand",
            )?);
        }
        if !cards::cant_search_library(game, you, target, src) {
            let lib = game.player(target).library.clone();
            let lib_match: Vec<ObjId> =
                lib.iter().copied().filter(|&c| game.obj(c).def.name.eq_ignore_ascii_case(name)).collect();
            if !lib.is_empty() && !lib_match.is_empty() {
                to_exile.extend(choose_cards(
                    game,
                    d,
                    you,
                    &lib,
                    &lib_match,
                    0,
                    lib_match.len(),
                    "cards with that name in library",
                )?);
            }
        }
    }
    for card in to_exile {
        game.move_to(card, Zone::Exile);
    }
    let mut lib = std::mem::take(&mut game.player_mut(target).library);
    game.rng.shuffle(&mut lib);
    game.player_mut(target).library = lib;
    Some(())
}
