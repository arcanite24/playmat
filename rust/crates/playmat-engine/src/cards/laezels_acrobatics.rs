//! Lae'zel's Acrobatics: "Exile all nontoken creatures you control, then roll a d20.
//! 1-9 | Return those cards to the battlefield under their owner's control at the beginning of the next end step.
//! 10-20 | Return those cards to the battlefield under their owner's control, then exile them again. Return those
//! cards to the battlefield under their owner's control at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LaezelsAcrobatics.LaezelsAcrobaticsEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let to_flicker: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.token && o.controller == you && game.has_type(id, CardType::Creature)
        })
        .collect();
    let mut exiled: Vec<(ObjId, u32)> = Vec::new();
    for id in &to_flicker {
        game.move_to(*id, Zone::Exile);
        if game.obj(*id).zone == Zone::Exile && !game.obj(*id).token {
            exiled.push((*id, game.obj(*id).zcc));
        }
    }
    let result = roll_die(game, you, 20, cx.source_id());
    if result <= 9 {
        if !exiled.is_empty() {
            let delayed = Delayed {
                rule: "At the beginning of the next end step, return those cards to the battlefield under their owner's control.".into(),
                sacrifice: Vec::new(),
                warp_exile: Vec::new(),
                effects: vec![EffectDef::ReturnToBattlefieldTargetEffect {
                    your_control: false,
                    tapped: false,
                    counters: None,
                }],
                source_zcc: cx.source.1,
                fixed: exiled,
                return_tapped: Vec::new(),
                targets: Vec::new(),
                condition: None,
            };
            game.at_next_end_step
                .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
        }
    } else {
        let mut returned: Vec<Target> = Vec::new();
        for (card, zcc) in exiled {
            if game.obj(card).zone == Zone::Exile && game.obj(card).zcc == zcc {
                let owner = game.obj(card).owner;
                enter_battlefield(game, d, card, owner, false);
                if d.stopped() {
                    return None;
                }
                if game.obj(card).zone == Zone::Battlefield {
                    returned.push(Target::Obj(card));
                }
            }
        }
        if !returned.is_empty() {
            cx.run_on(
                game,
                d,
                &[EffectDef::ExileReturnBattlefieldNextEndStepTargetEffect {
                    your_control: false,
                    tapped: false,
                    counters: None,
                }],
                returned,
            );
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
