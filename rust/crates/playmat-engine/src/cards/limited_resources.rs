//! Limited Resources: "When Limited Resources enters, each player chooses five lands they control and sacrifices the
//! rest."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("LimitedResources.LimitedResourcesEffect", apply),
    Handler::rule("LimitedResources.CantPlayLandEffect", Rule::CantPlayLands(cant_play_land)),
];

fn cant_play_land(_game: &Game, _cx: &StaticCx, _seat: Seat) -> bool {
    true
}

/// Each player in turn order starting from the controller chooses up to five lands they control and sacrifices the rest.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let players: Vec<Seat> =
        (0..game.seats()).map(|i| (you + i) % game.seats()).filter(|s| !game.player(*s).lost).collect();
    for p in players {
        let lands: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|o| game.obj(*o).controller == p && game.has_type(*o, CardType::Land))
            .collect();
        let keep = 5.min(lands.len());
        let chosen = if keep > 0 { choose_cards(game, d, p, &lands, &lands, keep, keep, "")? } else { Vec::new() };
        for land in lands {
            if !chosen.contains(&land) && game.obj(land).zone == Zone::Battlefield {
                sacrifice(game, land);
            }
        }
    }
    Some(())
}
