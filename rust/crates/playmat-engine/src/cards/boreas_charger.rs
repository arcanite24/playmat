//! Boreas Charger: "Flying. When Boreas Charger leaves the battlefield, choose an opponent who controls more lands
//! than you. Search your library for a number of Plains cards equal to the difference, reveal those cards, put one of
//! them onto the battlefield tapped and the rest into your hand, then shuffle."

use super::*;
use crate::card::{Pred, PutCards};

pub const HANDLERS: &[Handler] = &[Handler::effect("BoreasCharger.BoreasChargerEffect", apply)];

/// Chooses an opponent controlling more lands than you, searches your library for up to that difference of Plains
/// cards, reveals them, puts one onto the battlefield tapped and the rest into your hand, then shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let land_count = |g: &Game, seat: Seat| -> usize {
        g.battlefield
            .iter()
            .filter(|p| g.obj(**p).controller == seat && g.has_type(**p, CardType::Land))
            .count()
    };
    let my_lands = land_count(game, you);
    let opponents: Vec<Seat> = game
        .opponents_of(you)
        .into_iter()
        .filter(|&p| land_count(game, p) > my_lands)
        .collect();
    let opponent = if opponents.is_empty() {
        None
    } else {
        loop {
            match ask(game, d, you, &Query::Target { players: opponents.clone(), objs: Vec::new(), required: true }) {
                Answer::Player(p) if opponents.contains(&p) => break Some(p),
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    let Some(opp) = opponent else {
        let mut library = game.player(you).library.clone();
        game.rng.shuffle(&mut library);
        game.player_mut(you).library = library;
        return Some(());
    };
    let diff = land_count(game, opp).abs_diff(my_lands);
    let plains_filter = Filter::of(vec![Pred::Subtype { s: "Plains".into() }]);
    let mut searched = search_library(game, d, you, &plains_filter, 0, diff, src)?;
    searched.retain(|c| game.obj(*c).zone == Zone::Library);
    if searched.is_empty() {
        let mut library = game.player(you).library.clone();
        game.rng.shuffle(&mut library);
        game.player_mut(you).library = library;
        return Some(());
    }
    let zcc = game.obj(src).zcc;
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc,
        paren: false,
        cards: searched.iter().map(|c| (*c, Zone::Library)).collect(),
    });
    // Matches BoreasCharger.java: prompts to pick one card from the revealed Plains, then reads target2.getFirstTarget().
    let _picked = choose_cards(game, d, you, &searched, &searched, 1, 1, "a card to put onto the battlefield tapped")?;
    let to_bf = searched.remove(0);
    if !put_cards(game, d, you, &[to_bf], PutCards::BattlefieldTapped) {
        return None;
    }
    let rest: Vec<ObjId> = searched.into_iter().filter(|c| game.obj(*c).zone == Zone::Library).collect();
    if !rest.is_empty() && !put_cards(game, d, you, &rest, PutCards::Hand) {
        return None;
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
