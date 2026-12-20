//! Kaya, Ghost Assassin: "0: Exile Kaya, Ghost Assassin or up to one target creature. Return that card to the
//! battlefield under its owner's control at the beginning of your next upkeep. You lose 2 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KayaGhostAssassin.KayaGhostAssassinEffect", apply)];

/// Exiles the targeted creature if one was chosen, otherwise exiles Kaya, schedules a delayed trigger to return the
/// exiled card at the beginning of the controller's next upkeep, and causes the controller to lose 2 life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    let target = cx.obj(0).unwrap_or(src);
    if game.obj(target).zone == Zone::Battlefield {
        game.move_to(target, Zone::Exile);
        if game.obj(target).zone == Zone::Exile && !game.obj(target).token {
            let zcc = game.obj(target).zcc;
            let delayed = Delayed {
                rule: "At the beginning of your next upkeep, return that card to the battlefield under its owner's control."
                    .into(),
                sacrifice: Vec::new(),
                warp_exile: Vec::new(),
                effects: vec![EffectDef::ReturnToBattlefieldTargetEffect {
                    your_control: false,
                    tapped: false,
                    counters: None,
                }],
                source_zcc: cx.source.1,
                fixed: vec![(target, zcc)],
                return_tapped: Vec::new(),
                targets: Vec::new(),
                condition: None,
            };
            game.at_first_upkeep.push(StackItem {
                delayed: Some(Arc::new(delayed)),
                ..StackItem::spell(src, you)
            });
        }
    }
    lose_life_by(game, you, 2, Some(src), false);
    Some(())
}
