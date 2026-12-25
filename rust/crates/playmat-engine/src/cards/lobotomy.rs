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
    let rule = item_rule(game, cx.item);
    let eligible: Vec<ObjId> = hand.iter().copied().filter(|&c| !is_basic_land(game, c)).collect();
    let chosen_name = if eligible.is_empty() {
        None
    } else {
        let picked = choose_cards(game, d, you, &hand, &eligible, 1, 1, &rule)?;
        picked.first().map(|&c| game.obj(c).name().to_string()).filter(|n| !n.is_empty())
    };
    let Some(name) = chosen_name.as_deref() else {
        return Some(());
    };

    // Matches `SearchTargetGraveyardHandLibraryForCardNameAndExileEffect.applySearchAndExile`:
    // Graveyard prompts only when matching cards exist; Hand and Library prompt whenever non-empty, even with 0 matches.
    let choose_or_empty = |game: &mut Game,
                           d: &mut dyn Decider,
                           shown: &[ObjId],
                           matched: &[ObjId],
                           prompt: &str|
     -> Option<Vec<ObjId>> {
        if shown.is_empty() {
            return Some(Vec::new());
        }
        if !matched.is_empty() {
            return choose_cards(game, d, you, shown, matched, 0, matched.len(), prompt);
        }
        loop {
            match ask(game, d, you, &Query::Cards { objs: Vec::new(), required: false }) {
                Answer::Stop => return None,
                Answer::Obj(_) | Answer::Player(_) | Answer::Unknown => {}
                _ => return Some(Vec::new()),
            }
            if d.stopped() {
                return None;
            }
        }
    };

    let gy = game.player(target).graveyard.clone();
    let gy_match: Vec<ObjId> = gy.iter().copied().filter(|&c| game.obj(c).name().eq_ignore_ascii_case(name)).collect();
    if !gy_match.is_empty() {
        let gy_count = gy_match.len();
        for card in choose_cards(game, d, you, &gy, &gy_match, gy_count, gy_count, &rule)? {
            game.move_to(card, Zone::Exile);
        }
    }

    let cur_hand = game.player(target).hand.clone();
    let h_match: Vec<ObjId> =
        cur_hand.iter().copied().filter(|&c| game.obj(c).name().eq_ignore_ascii_case(name)).collect();
    for card in choose_or_empty(game, d, &cur_hand, &h_match, &rule)? {
        game.move_to(card, Zone::Exile);
    }

    let lib = game.player(target).library.clone();
    if !lib.is_empty() && !cards::cant_search_library(game, you, target, src) {
        let limit = cards::search_limit(game, you, target);
        let len = limit.map_or(lib.len(), |n| n.min(lib.len()));
        let mut shown = lib[..len].to_vec();
        shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
        let lib_match: Vec<ObjId> =
            shown.iter().copied().filter(|&c| game.obj(c).name().eq_ignore_ascii_case(name)).collect();
        game.searching = Some((shown.clone(), Vec::new()));
        let lib_chosen = choose_or_empty(game, d, &shown, &lib_match, &rule);
        game.searching = None;
        for card in lib_chosen? {
            game.move_to(card, Zone::Exile);
        }
    }

    let mut lib = std::mem::take(&mut game.player_mut(target).library);
    game.rng.shuffle(&mut lib);
    game.player_mut(target).library = lib;
    Some(())
}
