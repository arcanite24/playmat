//! A Jedi's Fervor: "Creatures you control gain indestructible until end of turn. If an opponent cast a black spell
//! this turn, that player sacrifices a creature or planeswalker."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("AJedisFervor.AJedisFervorEffect", apply)
    .filters(&["StaticFilters.FILTER_CONTROLLED_PERMANENT_CREATURE_OR_PLANESWALKER"])];

/// Each opponent who cast a black spell this turn (`SpellsCastWatcher`) chooses a creature or planeswalker they
/// control (`TargetSacrifice`), then the chosen permanents are sacrificed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opponents_black: Vec<Seat> = game
        .opponents_of(you)
        .into_iter()
        .filter(|&opp| game.watch.spells.iter().any(|s| s.caster == opp && game.colors(s.card).contains(&Color::B)))
        .collect();
    let mut perms = Vec::new();
    for opp in opponents_black {
        let possible: Vec<ObjId> = matching(game, &cx.filters[0], opp, cx.source_id())
            .into_iter()
            .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == opp)
            .collect();
        if !possible.is_empty() {
            perms.extend(choose_cards(game, d, opp, &possible, &possible, 1, 1, "sacrifice")?);
        }
    }
    for perm in perms {
        if game.obj(perm).zone == Zone::Battlefield {
            sacrifice(game, perm);
        }
    }
    Some(())
}
