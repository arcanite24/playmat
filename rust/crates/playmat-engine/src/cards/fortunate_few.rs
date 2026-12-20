//! Fortunate Few: "Choose a nonland permanent you don't control, then each other player chooses a nonland
//! permanent they don't control that hasn't been chosen this way. Destroy all other nonland permanents."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FortunateFew.FortunateFewEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let rule = item_rule(game, cx.item);
    let mut chosen: Vec<ObjId> = Vec::new();
    for offset in 0..n {
        let seat = (you + offset) % n;
        if game.player(seat).lost {
            continue;
        }
        let possible: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|o| {
                !game.has_type(*o, CardType::Land)
                    && game.obj(*o).controller != seat
                    && !chosen.contains(o)
                    && !game.obj(*o).phased_out
            })
            .collect();
        if possible.is_empty() {
            continue;
        }
        let picked = choose_cards(game, d, seat, &possible, &possible, 1, 1, &rule)?;
        if let Some(&perm) = picked.first() {
            chosen.push(perm);
            if log::kept(game) {
                let line = format!("{} has chosen: {}", log::player(seat), game.obj(perm).name());
                log::inform(game, line);
            }
        }
    }
    let to_destroy: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| !game.has_type(*o, CardType::Land) && !chosen.contains(o))
        .collect();
    for p in to_destroy {
        if game.obj(p).zone == Zone::Battlefield {
            destroy_with(game, p, true);
        }
    }
    Some(())
}
