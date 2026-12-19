//! The Five Doctors: "Search your library and/or graveyard for up to five Doctor cards, reveal them, and put them into
//! your hand. If you search your library this way, shuffle. If this spell was kicked, put those cards onto the
//! battlefield instead of putting them into your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheFiveDoctors.TheFiveDoctorsEffect", apply)];

/// Optionally searches your library and/or graveyard for up to five Doctor cards total, puts them onto the
/// battlefield if kicked or into your hand otherwise, and shuffles if you searched your library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut cards_found = Vec::new();
    let mut need_shuffle = false;
    if choose_use(game, d, you, "Search your library for up to five Doctor cards?")? {
        let filter = Filter::of(vec![Pred::Subtype { s: "Doctor".into() }]);
        let found = search_library(game, d, you, &filter, 0, 5, src)?;
        cards_found.extend(found);
        need_shuffle = true;
    }
    let cards_left = 5usize.saturating_sub(cards_found.len());
    if cards_left > 0 {
        let msg = format!(
            "Search your graveyard for up to {} Doctor card{}?",
            log::number(cards_left),
            if cards_left > 1 { "s" } else { "" }
        );
        if choose_use(game, d, you, &msg)? {
            let gy = game.player(you).graveyard.clone();
            if !gy.is_empty() {
                let matching: Vec<ObjId> = gy.iter().copied().filter(|&c| game.has_subtype(c, "Doctor")).collect();
                let chosen = choose_cards(game, d, you, &gy, &matching, 0, cards_left, "")?;
                cards_found.extend(chosen);
            }
        }
    }
    if !cards_found.is_empty() {
        if cx.item.kicked {
            for card in cards_found {
                put_onto_battlefield(game, d, card, you);
                if d.stopped() {
                    return None;
                }
            }
        } else {
            for card in cards_found {
                game.move_to(card, Zone::Hand);
            }
        }
    }
    if need_shuffle {
        let mut library = std::mem::take(&mut game.player_mut(you).library);
        game.rng.shuffle(&mut library);
        game.player_mut(you).library = library;
    }
    Some(())
}
