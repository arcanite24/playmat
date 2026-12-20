//! Aven Courier: "Whenever Aven Courier attacks, choose a counter on a permanent you control. Put a counter of that
//! kind on target permanent you control if it doesn't have a counter of that kind on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AvenCourier.AvenCourierEffect", apply)];

fn cap_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let mut types: Vec<String> = Vec::new();
    for p in game.battlefield.iter().copied() {
        let o = game.obj(p);
        if o.controller == controller && !o.phased_out {
            for (name, count) in &o.counters {
                if *count > 0 && !types.contains(name) {
                    types.push(name.clone());
                }
            }
        }
    }
    let types = java_hash_order(types);
    let counter_type = match types.len() {
        0 => return Some(()),
        1 => types[0].clone(),
        2 => {
            let msg = format!("Choose a counter to put on {}", game.obj(perm).name());
            if ask_choice_bool(game, d, controller, msg, cap_first(&types[0]), cap_first(&types[1]))? {
                types[0].clone()
            } else {
                types[1].clone()
            }
        }
        _ => {
            let q = Query::Choice { message: "Choose".into(), choices: types.clone() };
            loop {
                match ask(game, d, controller, &q) {
                    Answer::Text(t) if types.contains(&t) => break t,
                    Answer::Stop => return None,
                    _ => {}
                }
                if d.stopped() {
                    return None;
                }
            }
        }
    };
    if game.obj(perm).counter(&counter_type) < 1 {
        put_counters(game, perm, &counter_type, 1, controller);
    }
    Some(())
}
