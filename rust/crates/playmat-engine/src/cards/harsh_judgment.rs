//! Harsh Judgment: "As Harsh Judgment enters the battlefield, choose a color. If an instant or sorcery spell of the
//! chosen color would deal damage to you, it deals that damage to its controller instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "HarshJudgment.HarshJudgmentEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

/// Finds the spell on the stack or currently resolving for `id`.
fn spell_item(game: &Game, id: ObjId) -> Option<&StackItem> {
    game.stack.iter().chain(game.resolving_item.iter()).find(|i| i.card == id && i.ability.is_none())
}

/// Damage to you from an instant or sorcery spell of the chosen color.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.kind != EventType::DamagePlayer || ev.player != cx.controller || ev.applied.contains(&cx.source) {
        return false;
    }
    let Some(color) = super::hall_of_triumph::chosen_color(game, cx.source) else {
        return false;
    };
    let Some(src) = ev.source else { return false };
    spell_item(game, src).is_some()
        && (game.has_type(src, CardType::Instant) || game.has_type(src, CardType::Sorcery))
        && game.colors(src).contains(&color)
}

/// Redirects that damage to the spell's controller.
fn replace(game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(src) = ev.source else { return false };
    let Some(controller) = spell_item(game, src).map(|i| i.controller) else {
        return false;
    };
    game.damage_applied = Some(ev.applied.clone());
    deal_damage(game, src, Target::Player(controller), ev.amount, ev.combat);
    true
}
