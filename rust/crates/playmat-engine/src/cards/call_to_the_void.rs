//! Call to the Void: "Each player secretly chooses a creature they control and a creature they don't control. Then
//! those choices are revealed. Destroy each creature chosen this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CallToTheVoid.CallToTheVoidEffect", apply)];

/// Each player chooses a creature they control and a creature they don't control (if any), then those choices are
/// announced and each chosen creature is destroyed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let seats = game.seats();
    let order: Vec<Seat> = (0..seats).map(|k| (controller + k) % seats).collect();
    let mut to_destroy: Vec<ObjId> = Vec::new();
    let mut announcements: Vec<(Seat, Vec<ObjId>)> = Vec::new();

    for seat in order {
        if game.player(seat).lost {
            continue;
        }
        let mine: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| {
                let o = game.obj(id);
                o.controller == seat && !o.phased_out && game.has_type(id, CardType::Creature)
            })
            .collect();
        let others: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| {
                let o = game.obj(id);
                o.controller != seat && !o.phased_out && game.has_type(id, CardType::Creature)
            })
            .collect();
        let mut picked_by_seat: Vec<ObjId> = Vec::new();
        if !mine.is_empty() {
            let chosen = choose_cards(game, d, seat, &mine, &mine, 1, 1, "creature you control to destroy")?;
            if let Some(&p) = chosen.first() {
                picked_by_seat.push(p);
                if !to_destroy.contains(&p) {
                    to_destroy.push(p);
                }
            }
        }
        if !others.is_empty() {
            let chosen = choose_cards(game, d, seat, &others, &others, 1, 1, "creature you don't control to destroy")?;
            if let Some(&p) = chosen.first() {
                picked_by_seat.push(p);
                if !to_destroy.contains(&p) {
                    to_destroy.push(p);
                }
            }
        }
        if !picked_by_seat.is_empty() {
            announcements.push((seat, picked_by_seat));
        }
    }

    if crate::log::kept(game) {
        for (seat, objs) in &announcements {
            let names: Vec<String> = objs.iter().map(|&id| crate::log::object(game, id)).collect();
            let joined = match names.as_slice() {
                [] => continue,
                [one] => one.clone(),
                [a, b] => format!("{a} and {b}"),
                _ => names.join(", "),
            };
            let line = format!("{} has chosen {joined}", crate::log::player(*seat));
            crate::log::inform(game, line);
        }
    }

    for p in to_destroy {
        if game.obj(p).zone == Zone::Battlefield {
            destroy(game, p);
        }
    }
    Some(())
}
