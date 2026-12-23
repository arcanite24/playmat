//! Thought Hemorrhage: "Name a nonland card. Target player reveals their hand. Thought Hemorrhage deals 3 damage to
//! that player for each card with that name revealed this way. Search that player's graveyard, hand, and library for
//! all cards with that name and exile them. Then that player shuffles." (`ThoughtHemorrhageEffect`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ThoughtHemorrhage.ThoughtHemorrhageEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.player(0) else { return Some(()) };
    let source = cx.source_id();
    let Some(chosen_name) = game.obj(source).chosen_name.clone().filter(|n| !n.is_empty()) else {
        return Some(());
    };
    let zcc = game.obj(source).zcc;
    let hand = game.player(target).hand.clone();
    if !hand.is_empty() {
        let cards = hand.iter().map(|&c| (c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source, zcc, paren: false, cards });
    }
    let found = hand.iter().filter(|&&c| game.obj(c).name() == chosen_name).count() as i32;
    if found > 0 {
        deal_damage(game, source, Target::Player(target), 3 * found, false);
    }

    // Search graveyard and hand for all cards with that name and exile them.
    let gy: Vec<ObjId> = game.player(target).graveyard.clone();
    let gy_hits: Vec<ObjId> = gy.into_iter().filter(|&c| game.obj(c).name() == chosen_name).collect();
    if !gy_hits.is_empty() {
        let chosen = choose_cards(
            game,
            d,
            you,
            &gy_hits,
            &gy_hits,
            0,
            gy_hits.len(),
            "cards with the chosen name in graveyard to exile",
        )?;
        for c in chosen {
            if game.obj(c).zone == Zone::Graveyard {
                game.move_to(c, Zone::Exile);
            }
        }
    }
    let hand_now = game.player(target).hand.clone();
    let hand_hits: Vec<ObjId> = hand_now.into_iter().filter(|&c| game.obj(c).name() == chosen_name).collect();
    if !hand_hits.is_empty() {
        let chosen = choose_cards(
            game,
            d,
            you,
            &hand_hits,
            &hand_hits,
            0,
            hand_hits.len(),
            "cards with the chosen name in hand to exile",
        )?;
        for c in chosen {
            if game.obj(c).zone == Zone::Hand {
                game.move_to(c, Zone::Exile);
            }
        }
    }
    if !cards::cant_search_library(game, you, target, source) {
        let mut shown = game.player(target).library.clone();
        if let Some(limit) = cards::search_limit(game, you, target) {
            shown.truncate(limit);
        }
        shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
        let lib_hits: Vec<ObjId> = shown.iter().copied().filter(|&c| game.obj(c).name() == chosen_name).collect();
        game.searching = Some((shown, Vec::new()));
        let chosen = if lib_hits.is_empty() {
            Some(Vec::new())
        } else {
            choose_cards(
                game,
                d,
                you,
                &lib_hits,
                &lib_hits,
                0,
                lib_hits.len(),
                "cards with the chosen name in library to exile",
            )
        };
        game.searching = None;
        for c in chosen? {
            if game.obj(c).zone == Zone::Library {
                game.move_to(c, Zone::Exile);
            }
        }
    }
    let mut lib = game.player(target).library.clone();
    game.rng.shuffle(&mut lib);
    game.player_mut(target).library = lib;
    Some(())
}
