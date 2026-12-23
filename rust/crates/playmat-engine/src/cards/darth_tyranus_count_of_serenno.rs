//! Darth Tyranus, Count of Serenno: "-3: Sacrifice an artifact. If you do, search your library for an artifact card
//! and put that card onto the battlefield. Shuffle. -6: Target player's life total becomes 5. Another target player's
//! life total becomes 30."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("DarthTyranusCountOfSerenno.DarthTyranusEffect", set_life_totals),
    Handler::effect("DarthTyranusCountOfSerenno.TransmuteArtifactEffect", transmute_artifact)
        .filters(&["StaticFilters.FILTER_PERMANENT_ARTIFACT", "StaticFilters.FILTER_CARD_ARTIFACT"]),
];

fn set_life_to(game: &mut Game, p: Seat, to: i32) {
    let old = game.player(p).life;
    if to > old {
        gain_life(game, p, to - old);
    } else if to < old {
        lose_life(game, p, old - to);
    }
}

fn set_life_totals(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let players: Vec<Seat> = cx
        .legal
        .iter()
        .flatten()
        .filter_map(|t| if let Target::Player(p) = t { Some(*p) } else { None })
        .collect();
    if players.len() >= 2 {
        set_life_to(game, players[0], 5);
        set_life_to(game, players[1], 30);
    }
    Some(())
}

fn transmute_artifact(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (Some(perm_filter), Some(card_filter)) = (cx.filters.first(), cx.filters.get(1)) else {
        return Some(());
    };
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.filter_matches(perm_filter, you, Some(cx.source_id()), id))
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let chosen = pick_objects(game, d, you, &possible, 1, 1)?;
    let Some(&sac) = chosen.first() else { return Some(()) };
    if game.obj(sac).zone != Zone::Battlefield {
        return Some(());
    }
    sacrifice(game, sac);
    if game.obj(sac).zone == Zone::Battlefield {
        return Some(());
    }
    let found = search_library(game, d, you, card_filter, 0, 1, cx.source_id())?;
    if let Some(&card) = found.first() {
        if game.obj(card).zone == Zone::Library {
            put_onto_battlefield(game, d, card, you);
            if d.stopped() {
                return None;
            }
        }
    }
    let mut lib = game.player(you).library.clone();
    game.rng.shuffle(&mut lib);
    game.player_mut(you).library = lib;
    Some(())
}
