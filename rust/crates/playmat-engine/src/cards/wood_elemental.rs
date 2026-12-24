//! Wood Elemental: "As Wood Elemental enters, sacrifice any number of untapped Forests. Wood Elemental's power and
//! toughness are each equal to the number of Forests sacrificed as it entered."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "WoodElemental.WoodElementalEffect",
    &[EventType::EntersBattlefield],
    applies,
    replace_d,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::EntersBattlefield && ev.target == Some(cx.source)
}

/// Asks the controller to sacrifice any number of untapped Forests they control and sets base P/T to that count.
fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, _ev: &mut Event) -> Option<bool> {
    let you = cx.controller;
    let src = cx.source;
    let pool: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.controller == you && !o.tapped && game.has_subtype(id, "Forest")
        })
        .collect();
    let count = if pool.is_empty() {
        0
    } else {
        let chosen = choose_cards_rounds(game, d, you, &pool, 0, pool.len())?;
        let mut sac = 0i32;
        for id in chosen {
            let o = game.obj(id);
            if o.zone == Zone::Battlefield {
                let zcc = o.zcc;
                sacrifice(game, id);
                let after = game.obj(id);
                if after.zone != Zone::Battlefield || after.zcc != zcc {
                    sac += 1;
                }
            }
        }
        sac
    };
    let ts = game.timestamp();
    let o = game.obj_mut(src);
    o.base_pt = Some((count, count));
    o.base_pt_at = ts;
    Some(false)
}
