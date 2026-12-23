//! Drafna's Restoration: "Put any number of target artifact cards from target player's graveyard on top of their library
//! in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::target(
        "DrafnasRestoration.DrafnasRestorationTarget",
        r#"new TargetCardInGraveyard(0, Integer.MAX_VALUE, new FilterArtifactCard("any number of artifact cards from that player's graveyard"))"#,
        in_targeted_players_graveyard,
    ),
    Handler::effect("DrafnasRestoration.DrafnasRestorationEffect", apply),
];

fn in_targeted_players_graveyard(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let Some(target_player) = game.chosen_before.iter().find_map(|t| match *t {
        Target::Player(p) => Some(p),
        _ => None,
    }) else {
        return true;
    };
    game.obj(id).owner == target_player && game.obj(id).zone == Zone::Graveyard
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let cards: Vec<ObjId> = cx.objs(1).into_iter().filter(|c| game.obj(*c).zone == Zone::Graveyard).collect();
    put_on_library(game, d, cx.controller(), &cards, true, true).then_some(())
}
