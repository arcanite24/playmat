//! Harsh Mercy: "Each player chooses a creature type. Destroy all creatures that aren't of a type chosen this way.
//! They can't be regenerated."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HarshMercy.HarshMercyEffect", apply)];

/// Each player in turn order chooses a creature type; destroys all creatures without any chosen type (no regeneration).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let seats = game.seats();
    let mut chosen_types: Vec<String> = Vec::new();
    for i in 0..seats {
        let seat = (controller + i) % seats;
        if game.player(seat).lost {
            continue;
        }
        let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
        let chosen = loop {
            match ask(game, d, seat, &q) {
                Answer::Text(t) => break t,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        if log::kept(game) {
            let line = format!("{}: {} has chosen {}", log::object(game, cx.source_id()), log::player(seat), chosen);
            log::inform(game, line);
        }
        if !chosen_types.contains(&chosen) {
            chosen_types.push(chosen);
        }
    }
    let to_destroy: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| {
            !game.obj(*id).phased_out
                && game.has_type(*id, CardType::Creature)
                && !chosen_types.iter().any(|ty| game.has_subtype(*id, ty))
        })
        .collect();
    for id in to_destroy {
        destroy_with(game, id, false);
    }
    Some(())
}
