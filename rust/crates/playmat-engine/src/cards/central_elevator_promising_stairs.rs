//! Central Elevator // Promising Stairs:
//! Central Elevator: "When you unlock this door, search your library for a Room card that doesn't have the same name as
//! a Room you control, reveal it, put it into your hand, then shuffle."
//! Promising Stairs: "At the beginning of your upkeep, surveil 1. You win the game if there are eight or more
//! different names among unlocked doors of Rooms you control."

use super::*;
use crate::card::{Filter, Pred};
use std::collections::HashSet;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("CentralElevatorPromisingStairs.ElevatorSearchEffect", search_room),
    Handler::condition("CentralElevatorPromisingStairs.PromisingStairsCondition", eight_unlocked_door_names),
    Handler::value("CentralElevatorPromisingStairs.UnlockedDoorNamesYouControlCount", unlocked_door_names_count),
];

/// Search your library for a Room card whose name does not match any Room permanent you control, reveal it, put it
/// into your hand, then shuffle.
fn search_room(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut preds = vec![Pred::Subtype { s: "Room".into() }];
    for &perm in game.battlefield.iter() {
        if game.obj(perm).controller == you && game.has_subtype(perm, "Room") {
            let name = game.obj(perm).name();
            if !name.is_empty() {
                preds.push(Pred::Not { x: Box::new(Pred::Name { n: name.to_string() }) });
            }
        }
    }
    let filter = Filter(preds);
    let found = search_library(game, d, you, &filter, 0, 1, cx.source_id())?;
    if let Some(&card) = found.first() {
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards: vec![(card, Zone::Library)],
        });
        game.move_to(card, Zone::Hand);
    }
    cx.run(game, d, &[EffectDef::ShuffleLibrarySourceEffect]);
    Some(())
}

/// Counts distinct names among unlocked doors of Room permanents you control.
/// Matches Java's algorithm: `permanent.getName()` lists unlocked door names joined by `" // "`.
fn unlocked_door_names_count(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let mut names: HashSet<String> = HashSet::new();
    for &perm in game.battlefield.iter() {
        if game.obj(perm).controller == you && game.has_subtype(perm, "Room") {
            let name = game.obj(perm).name();
            if name.is_empty() {
                continue;
            }
            if name.contains(" // ") {
                for part in name.split(" // ") {
                    names.insert(part.to_string());
                }
            } else {
                names.insert(name.to_string());
            }
        }
    }
    names.len() as i32
}

/// True when you control Rooms with eight or more different unlocked door names.
fn eight_unlocked_door_names(game: &Game, you: Seat, source: ObjId) -> bool {
    unlocked_door_names_count(game, you, source, 0) >= 8
}
