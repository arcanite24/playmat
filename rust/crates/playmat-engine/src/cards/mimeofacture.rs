//! Mimeofacture: "Replicate {3}{U}. Choose target permanent an opponent controls. Search that player's library for a
//! card with the same name and put it onto the battlefield under your control. Then that player shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Mimeofacture.MimeofactureEffect", apply)];

/// Searches the targeted permanent's controller's library for a card with the same name, puts it onto the battlefield
/// under the spell's controller's control, and then shuffles that library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let opp = game.obj(perm).controller;
    if game.player(opp).lost {
        return Some(());
    }
    let target_name = game.obj(perm).name().to_string();

    let mut chosen = None;
    if !cards::cant_search_library(game, you, opp, src) {
        let mut library = game.player(opp).library.clone();
        if let Some(n) = cards::search_limit(game, you, opp) {
            library.truncate(n);
        }
        let mut shown = library.clone();
        shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
        let matching: Vec<ObjId> =
            library.iter().copied().filter(|&c| game.obj(c).name() == target_name).collect();
        game.searching = Some((shown, Vec::new()));
        let picked = search_matching(game, d, you, &matching)?;
        game.searching = None;
        chosen = picked.first().copied();
        if opp != you {
            let sources = game.trigger_sources();
            let fired = game.triggers(sources, |_, _, seat, t| {
                matches!(t, Trigger::OpponentSearchesLibrary) && seat != you
            });
            game.pending.extend(fired);
        }
    }

    if let Some(card) = chosen {
        put_onto_battlefield(game, d, card, you);
        if d.stopped() {
            return None;
        }
    }

    let mut library = std::mem::take(&mut game.player_mut(opp).library);
    game.rng.shuffle(&mut library);
    game.player_mut(opp).library = library;
    Some(())
}

/// Prompts `seat` to pick up to one card from `candidates` during a library search.
fn search_matching(
    game: &mut Game,
    d: &mut dyn Decider,
    seat: Seat,
    candidates: &[ObjId],
) -> Option<Vec<ObjId>> {
    if candidates.is_empty() {
        return Some(Vec::new());
    }
    loop {
        match ask(game, d, seat, &Query::Cards { objs: candidates.to_vec(), required: false }) {
            Answer::Obj(o) if candidates.contains(&o) => return Some(vec![o]),
            Answer::Bool(_) => return Some(Vec::new()),
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    }
}
