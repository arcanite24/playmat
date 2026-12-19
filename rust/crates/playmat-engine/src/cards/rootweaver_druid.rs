//! Rootweaver Druid: "When Rootweaver Druid enters, each opponent may search their library for up to three basic land
//! cards. They each put one of those cards onto the battlefield tapped under your control and the rest onto the
//! battlefield tapped under their control. Then each player who searched their library this way shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RootweaverDruid.RootweaverDruidEffect", apply)
    .filters(&["StaticFilters.FILTER_CARD_BASIC_LAND"])];

/// Each opponent may search for up to three basic lands, giving one to you tapped and the rest to themselves tapped.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut mine: Vec<ObjId> = Vec::new();
    let mut theirs: Vec<ObjId> = Vec::new();
    for opp in game.opponents_of(you) {
        if !choose_use(game, d, opp, "Search your library?")? {
            continue;
        }
        let found = search_library(game, d, opp, &cx.filters[0], 0, 3, cx.source_id())?;
        let mut library = std::mem::take(&mut game.player_mut(opp).library);
        game.rng.shuffle(&mut library);
        game.player_mut(opp).library = library;
        if found.is_empty() {
            continue;
        }
        let picked = choose_cards(game, d, opp, &found, &found, 1, 1, &item_rule(game, cx.item))?;
        for c in found {
            if picked.contains(&c) {
                mine.push(c);
            } else {
                theirs.push(c);
            }
        }
    }
    for c in mine {
        if game.obj(c).zone == Zone::Library {
            enter_battlefield(game, d, c, you, false);
            if d.stopped() {
                return None;
            }
            if game.obj(c).zone == Zone::Battlefield {
                game.obj_mut(c).tapped = true;
            }
        }
    }
    for c in theirs {
        if game.obj(c).zone == Zone::Library {
            let owner = game.obj(c).owner;
            enter_battlefield(game, d, c, owner, false);
            if d.stopped() {
                return None;
            }
            if game.obj(c).zone == Zone::Battlefield {
                game.obj_mut(c).tapped = true;
            }
        }
    }
    Some(())
}
