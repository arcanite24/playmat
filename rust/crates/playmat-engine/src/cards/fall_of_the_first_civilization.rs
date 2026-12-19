//! Fall of the First Civilization (Chapter III): "Each player chooses three nonland permanents they control. Destroy
//! all other nonland permanents."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FallOfTheFirstCivilization.FallOfTheFirstCivilizationEffect", apply)];

fn concat_with_and(names: &[String]) -> String {
    match names.len() {
        0 => String::new(),
        1 => names[0].clone(),
        2 => format!("{} and {}", names[0], names[1]),
        _ => format!("{}, and {}", names[..names.len() - 1].join(", "), names[names.len() - 1]),
    }
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let seats = game.seats();
    let mut saved: Vec<ObjId> = Vec::new();
    for offset in 0..seats {
        let player = (controller + offset) % seats;
        if game.player(player).lost {
            continue;
        }
        let perms: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| game.obj(p).controller == player && !game.has_type(p, CardType::Land))
            .collect();
        let to_save = if perms.len() <= 3 {
            perms
        } else {
            choose_cards(game, d, player, &perms, &perms, 3, 3, "to prevent being destroyed")?
        };
        if log::kept(game) {
            if to_save.is_empty() {
                log::inform(game, format!("{} chooses no permanents", log::player(player)));
            } else {
                let names: Vec<String> = to_save.iter().map(|&p| log::object(game, p)).collect();
                log::inform(game, format!("{} chooses {}", log::player(player), concat_with_and(&names)));
            }
        }
        saved.extend(to_save);
    }
    let to_destroy: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| !game.has_type(p, CardType::Land) && !saved.contains(&p))
        .collect();
    for perm in to_destroy {
        destroy(game, perm);
    }
    Some(())
}
