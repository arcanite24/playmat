//! Rainbow Vale: "{T}: Add one mana of any color. An opponent gains control of Rainbow Vale at the beginning of the
//! next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("RainbowVale.RainbowValeEffect", apply),
    Handler::effect("RainbowVale.OpponentGainControlEffect", opponent_gain_control),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let src_zcc = cx.source.1;
    if game.obj(src).zone != Zone::Battlefield || game.obj(src).zcc != src_zcc {
        return Some(());
    }
    let Ok(eff) = serde_json::from_value::<EffectDef>(serde_json::json!({
        "class": "CardEffect",
        "handler": "RainbowVale.OpponentGainControlEffect"
    })) else {
        return Some(());
    };
    let delayed = Delayed {
        rule: "At the beginning of the next end step, an opponent gains control of {this}.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![eff],
        source_zcc: src_zcc,
        fixed: vec![(src, src_zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, cx.controller()) });
    Some(())
}

fn opponent_gain_control(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let src_zcc = cx.source.1;
    let controller = cx.controller();
    if game.obj(src).zone != Zone::Battlefield || game.obj(src).zcc != src_zcc {
        return Some(());
    }
    let opps: Vec<Seat> = (0..game.seats()).filter(|&p| p != controller).collect();
    if opps.is_empty() {
        return Some(());
    }
    let opp = if opps.len() == 1 {
        opps[0]
    } else {
        let q = Query::Target { players: opps.clone(), objs: Vec::new(), required: true };
        loop {
            match ask(game, d, controller, &q) {
                Answer::Player(p) if opps.contains(&p) => break p,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    let before = game.obj(src).controller;
    game.control_changes.push(crate::state::ControlChange {
        target: src,
        zcc: src_zcc,
        to: opp,
        before,
        until: crate::state::ControlUntil::Forever,
    });
    set_controller(game, src, opp);
    if log::kept(game) {
        log::inform(game, format!("{} is now controlled by {}", log::object(game, src), log::player(opp)));
    }
    Some(())
}
