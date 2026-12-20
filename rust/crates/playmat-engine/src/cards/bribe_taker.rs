//! Bribe Taker: "When Bribe Taker enters the battlefield, for each kind of counter on permanents you control, you may
//! put your choice of a +1/+1 counter or a counter of that kind on Bribe Taker."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BribeTaker.BribeTakerEffect", apply)];

const PLUS: &str = "+1/+1";

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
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
    let mut types = java_hash_order(types);
    if let Some(pos) = types.iter().position(|t| t == PLUS) {
        let msg = format!("Put a {} counter on {}?", PLUS, game.obj(src).name());
        if choose_use(game, d, controller, &msg)? {
            put_counters(game, src, PLUS, 1, controller);
        }
        types.remove(pos);
    }
    for c_type in types {
        let name = game.obj(src).name().to_string();
        let ask_msg = format!("Put a {} counter or {} counter on {}?", c_type, PLUS, name);
        if !choose_use(game, d, controller, &ask_msg)? {
            continue;
        }
        let pick_msg = format!("Choose {} counter or {} counter", c_type, PLUS);
        let chosen = if ask_choice_bool(game, d, controller, pick_msg, c_type.clone(), PLUS)? {
            c_type
        } else {
            PLUS.to_string()
        };
        put_counters(game, src, &chosen, 1, controller);
    }
    Some(())
}
