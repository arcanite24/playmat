//! Gilraen, Dunedain Protector: "{2}, {T}: Exile another target creature you control. You may return that card to the
//! battlefield under its owner's control. If you don't, at the beginning of the next end step, return that card to the
//! battlefield under its owner's control with a vigilance counter and a lifelink counter on it."

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("GilraenDunedainProtector.GilraenDunedainProtectorEffect", apply),
    Handler::effect("GilraenDunedainProtector.GilraenReturnWithCounters", return_with_counters),
];

/// Exiles the target creature, then either returns it now or schedules it to return at the next end step with
/// vigilance and lifelink counters.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let old_zcc = game.obj(target).zcc;
    game.move_to(target, Zone::Exile);
    let is_exiled = !game.obj(target).token
        && game.obj(target).zone == Zone::Exile
        && game.obj(target).zcc == old_zcc + 1;
    let fixed = if is_exiled { vec![(target, game.obj(target).zcc)] } else { Vec::new() };
    if choose_use(game, d, you, "Return that card to the battlefield now?")? {
        if is_exiled {
            let owner = game.obj(target).owner;
            if !put_cards(game, d, owner, &[target], crate::card::PutCards::Battlefield) {
                return None;
            }
        }
    } else {
        let back: EffectDef = serde_json::from_value(serde_json::json!({
            "class": "CardEffect",
            "handler": "GilraenDunedainProtector.GilraenReturnWithCounters"
        }))
        .ok()?;
        let delayed = Delayed {
            rule: "At the beginning of the next end step, return that card to the battlefield under its owner's control with a vigilance counter and a lifelink counter on it.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![back],
            source_zcc: cx.source.1,
            fixed,
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    }
    Some(())
}

/// Returns the exiled card under its owner's control with a vigilance counter and a lifelink counter.
fn return_with_counters(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let cards = cx.objs(0);
    cx.run(
        game,
        d,
        &[EffectDef::ReturnToBattlefieldTargetEffect { your_control: false, tapped: false, counters: None }],
    );
    if d.stopped() {
        return None;
    }
    for c in cards {
        if game.obj(c).zone == Zone::Battlefield {
            add_counters_by(game, c, "vigilance", 1, Some(cx.controller()));
            add_counters_by(game, c, "lifelink", 1, Some(cx.controller()));
        }
    }
    Some(())
}
