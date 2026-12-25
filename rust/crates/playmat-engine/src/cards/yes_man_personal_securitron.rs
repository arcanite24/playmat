//! Yes Man, Personal Securitron:
//! - "{T}: Target opponent gains control of Yes Man, Personal Securitron. When they do, you draw two cards and put a
//!   quest counter on Yes Man. Activate only during your turn."
//! - "Wild Card - When Yes Man leaves the battlefield, its owner creates a tapped 1/1 white Soldier creature token for
//!   each quest counter on it."

use super::*;
use crate::card::Amount;
use crate::state::{ControlChange, ControlUntil, Delayed};

pub const HANDLERS: &[Handler] = &[
    Handler::effect("YesManPersonalSecuritron.YesManPersonalSecuritronControlEffect", give_control)
        .effects(&["new DrawCardSourceControllerEffect(2)"]),
    Handler::effect("YesManPersonalSecuritron.YesManPersonalSecuritronLeavesEffect", leaves_tokens)
        .tokens(&["SoldierToken"]),
];

fn give_control(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let Some(opp) = cx.player(0) else { return Some(()) };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let before = game.obj(src).controller;
    if before == opp {
        return Some(());
    }
    game.control_changes.push(ControlChange {
        target: src,
        zcc,
        to: opp,
        before,
        until: ControlUntil::Forever,
    });
    set_controller(game, src, opp);
    refresh_control(game);
    let mut effects = Vec::new();
    if let Some(draw_eff) = cx.effects.first() {
        effects.push(draw_eff.clone());
    }
    effects.push(EffectDef::AddCountersTargetEffect {
        counter: crate::card::CounterDef { name: "quest".into(), amount: 1 },
        value: None,
        second: false,
    });
    let delayed = Delayed {
        rule: "When they do, you draw two cards and put a quest counter on Yes Man..".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects,
        source_zcc: zcc,
        fixed: vec![(src, zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}

fn leaves_tokens(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(tok) = cx.tokens.first() else { return Some(()) };
    let src = cx.source_id();
    let o = game.obj(src);
    let owner = o.owner;
    let count = if o.zone == Zone::Battlefield {
        o.counter("quest")
    } else {
        o.lki_counters.iter().filter(|(k, _)| k == "quest").map(|(_, n)| *n).sum()
    };
    if count <= 0 {
        return Some(());
    }
    let e = EffectDef::CreateTokenEffect {
        token: tok.clone(),
        amount: Amount::Fixed(count),
        tapped_and_attacking: false,
        tapped: true,
        attacking: false,
        sacrifice_at_end_of_combat: false,
        sacrifice_at_next_end_step: false,
        haste_until_end_of_turn: false,
        also: None,
        additional_tokens: Vec::new(),
        attach_source: None,
    };
    cx.run_as(game, d, &[e], owner);
    (!d.stopped()).then_some(())
}
