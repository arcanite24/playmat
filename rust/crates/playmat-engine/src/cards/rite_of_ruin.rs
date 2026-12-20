//! Rite of Ruin: "Choose an order for artifacts, creatures, and lands. Each player sacrifices one permanent of the first
//! type, sacrifices two of the second type, then sacrifices three of the third type."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RiteOfRuin.RiteOfRuinEffect", apply)];

/// Controller orders artifacts, creatures, and lands; each player then sacrifices 1, 2, and 3 permanents in that order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut choices = vec!["Artifacts".to_string(), "Creatures".to_string(), "Lands".to_string()];
    let mut order: Vec<CardType> = Vec::with_capacity(3);

    while choices.len() > 1 {
        let q = Query::Choice { message: "Choose a card type".into(), choices: choices.clone() };
        let picked = loop {
            match ask(game, d, you, &q) {
                Answer::Text(t) if choices.contains(&t) => break t,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        order.push(card_type_for(&picked));
        choices.retain(|c| c != &picked);
    }
    if let Some(last) = choices.first() {
        order.push(card_type_for(last));
    }

    let seats = game.seats();
    for (idx, ct) in order.into_iter().enumerate() {
        let count = idx + 1;
        let mut chosen_all = Vec::new();
        for offset in 0..seats {
            let p = (you + offset) % seats;
            let possible: Vec<ObjId> = game
                .battlefield
                .iter()
                .copied()
                .filter(|&id| !game.obj(id).phased_out && game.obj(id).controller == p && game.has_type(id, ct))
                .collect();
            let n = count.min(possible.len());
            if n == 0 {
                continue;
            }
            let chosen = choose_cards(game, d, p, &possible, &possible, n, n, "sacrifice")?;
            chosen_all.extend(chosen);
        }
        for o in chosen_all {
            if game.obj(o).zone == Zone::Battlefield {
                sacrifice(game, o);
            }
        }
    }
    Some(())
}

fn card_type_for(name: &str) -> CardType {
    match name {
        "Artifacts" => CardType::Artifact,
        "Creatures" => CardType::Creature,
        _ => CardType::Land,
    }
}
