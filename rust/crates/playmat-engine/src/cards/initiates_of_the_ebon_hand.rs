//! Initiates of the Ebon Hand: "{1}: Add {B}. If this ability has been activated four or more times this turn,
//! sacrifice Initiates of the Ebon Hand at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("InitiatesOfTheEbonHand.InitiatesOfTheEbonHandEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    let key = format!("initiates_ebon_hand_{zcc}");
    game.inc_turn_watch(&key, src, 1);
    if game.get_turn_watch(&key, src) == 4 {
        let delayed = Delayed {
            rule: "At the beginning of the next end step, sacrifice {this}.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::SacrificeSourceEffect],
            source_zcc: zcc,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step.push(StackItem {
            delayed: Some(Arc::new(delayed)),
            ..StackItem::spell(src, cx.controller())
        });
    }
    Some(())
}
