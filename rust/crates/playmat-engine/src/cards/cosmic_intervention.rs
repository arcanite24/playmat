//! Cosmic Intervention: "If a permanent you control would be put into a graveyard from the battlefield this turn, exile
//! it instead. Return it to the battlefield under its owner's control at the beginning of the next end step. Foretell
//! {1}{W}"

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "CosmicIntervention.CosmicInterventionReplacementEffect",
    &[EventType::ZoneChange],
    applies,
    replace,
)];

/// Matches a permanent controlled by the spell's controller moving from the battlefield to a graveyard.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.from != Some(Zone::Battlefield) || ev.to != Some(Zone::Graveyard) {
        return false;
    }
    ev.target.is_some_and(|id| game.obj(id).controller == cx.controller)
}

/// Exiles the permanent instead and, if it is not a token, schedules a delayed trigger to return it to the battlefield
/// under its owner's control at the beginning of the next end step.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(id) = ev.target else { return false };
    let o = game.obj(id);
    if !o.token {
        let name = o.name().to_string();
        let expected_zcc = o.zcc + 1;
        let delayed = Delayed {
            rule: format!("return {name} to the battlefield under its owner's control"),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::ReturnToBattlefieldTargetEffect {
                your_control: false,
                tapped: false,
                counters: None,
            }],
            source_zcc: game.obj(cx.source).zcc,
            fixed: vec![(id, expected_zcc)],
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step.push(StackItem {
            delayed: Some(Arc::new(delayed)),
            ..StackItem::spell(cx.source, cx.controller)
        });
    }
    ev.to = Some(Zone::Exile);
    false
}
