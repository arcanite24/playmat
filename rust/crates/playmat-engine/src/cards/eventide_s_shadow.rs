//! Eventide's Shadow: "Remove any number of counters from among permanents on the battlefield. You draw cards and
//! lose life equal to the number of counters removed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EventidesShadow.EventidesShadowEffect", apply)];

/// Chooses permanents with counters, removes chosen numbers of counters, then draws cards and loses life equal to total.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let with_counters: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.obj(o).counters.iter().any(|(_, n)| *n > 0))
        .collect();
    let chosen = choose_cards(game, d, you, &with_counters, &with_counters, 0, usize::MAX, "to remove counters from")?;
    let mut total = 0;
    for perm in chosen {
        if game.obj(perm).zone != Zone::Battlefield {
            continue;
        }
        let names = java_hash_order(
            game.obj(perm).counters.iter().filter(|(_, n)| *n > 0).map(|(k, _)| k.clone()).collect(),
        );
        if names.is_empty() {
            continue;
        }
        let bounds: Vec<(i32, i32)> = names.iter().map(|k| (0, game.obj(perm).counter(k))).collect();
        let Some(values) = multi_amount_labeled(
            game,
            d,
            you,
            vec![0; names.len()],
            bounds,
            (0, i32::MAX),
            names.clone(),
            "Choose counters",
            "Remove counters",
        ) else {
            if d.stopped() {
                return None;
            }
            continue;
        };
        for (name, v) in names.iter().zip(values) {
            if v <= 0 {
                continue;
            }
            let ob = game.obj_mut(perm);
            let actual = v.min(ob.counter(name)).max(0);
            if actual > 0 {
                ob.add_counters(name, -actual);
                ob.counters.retain(|(_, k)| *k > 0);
                total += actual;
            }
        }
    }
    if total < 1 {
        return Some(());
    }
    draw(game, you, total as usize);
    lose_life_by(game, you, total, Some(cx.source_id()), false);
    Some(())
}
