//! Blue, Loyal Raptor: "Partner with Owen Grady, Raptor Trainer. For each kind of counter on Blue, Loyal Raptor,
//! each other Dinosaur you control enters the battlefield with a counter of that kind on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "BlueLoyalRaptor.BlueLoyalRaptorEffect",
    &[EventType::EntersBattlefield],
    applies,
    replace,
)];

/// `ENTERS_THE_BATTLEFIELD` of another Dinosaur you control
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    id != cx.source && ev.player == cx.controller && game.has_subtype(id, "Dinosaur")
}

/// Adds one counter of each kind currently on Blue, Loyal Raptor to the entering Dinosaur
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(id) = ev.target else { return false };
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let mut kinds: Vec<String> = Vec::new();
    for (name, count) in &game.obj(cx.source).counters {
        if *count > 0 && !kinds.iter().any(|k| k == name) {
            kinds.push(name.clone());
        }
    }
    for name in kinds {
        add_counters_by(game, id, &name, 1, Some(cx.controller));
    }
    false
}
