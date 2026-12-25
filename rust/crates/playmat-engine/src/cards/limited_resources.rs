//! Limited Resources: "When Limited Resources enters, each player chooses five lands they control and sacrifices the
//! rest."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("LimitedResources.LimitedResourcesEffect", apply),
    Handler::rule("LimitedResources.CantPlayLandEffect", Rule::CantPlayLands(cant_play_land)),
];

fn cant_play_land(game: &Game, _cx: &StaticCx, _seat: Seat) -> bool {
    game.battlefield.iter().filter(|&&o| game.has_type(o, CardType::Land)).count() >= 10
}

/// Each player in turn order starting from the controller chooses `min(5, own_lands)` lands on the battlefield
/// (`new TargetLandPermanent(min(5, lands))` in XMage) and sacrifices the rest of their lands.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let players: Vec<Seat> =
        (0..game.seats()).map(|i| (you + i) % game.seats()).filter(|s| !game.player(*s).lost).collect();
    let rule = item_rule(game, cx.item);
    for p in players {
        let own_lands: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|o| !game.obj(*o).phased_out && game.obj(*o).controller == p && game.has_type(*o, CardType::Land))
            .collect();
        let all_lands: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|o| !game.obj(*o).phased_out && game.has_type(*o, CardType::Land))
            .collect();
        let keep = 5.min(own_lands.len());
        let chosen = if keep > 0 {
            choose_cards(game, d, p, &all_lands, &all_lands, keep, keep, &rule)?
        } else {
            Vec::new()
        };
        for land in own_lands {
            if !chosen.contains(&land) && game.obj(land).zone == Zone::Battlefield {
                sacrifice(game, land);
            }
        }
    }
    Some(())
}
