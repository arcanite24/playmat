//! Forcefield: "{1}: The next time an unblocked creature of your choice would deal combat damage to you this turn,
//! prevent all but 1 of that damage."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Forcefield.ForcefieldEffect", apply).effects(&["new ForcefieldPreventionEffect()"]),
    Handler::replacement("Forcefield.ForcefieldPreventionEffect", &[EventType::DamagePlayer], applies, replace),
];

/// Chooses an unblocked attacking creature and sets up a one-shot prevention effect for its next combat damage to
/// the controller this turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let unblocked: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| game.has_type(*o, CardType::Creature) && game.obj(*o).attacking.is_some() && !game.obj(*o).blocked)
        .collect();
    if unblocked.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &unblocked, &unblocked, 1, 1, "choose an unblocked creature")?;
    let Some(&creature) = chosen.first() else { return Some(()) };
    if log::kept(game) {
        let line = format!(
            "{}: {} has chosen {}",
            log::object(game, cx.source_id()),
            log::player(you),
            log::object(game, creature)
        );
        log::inform(game, line);
    }
    cx.run_on(game, d, cx.effects, vec![Target::Obj(creature)]);
    if d.stopped() {
        return None;
    }
    Some(())
}

/// Combat damage to the controller from the chosen creature while the one-shot prevention has not yet triggered.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, true)
        && cx.left(game, 1) > 0
        && ev.player == cx.controller
        && cx.target_obj(game, 0).is_some_and(|o| ev.source == Some(o))
}

/// Prevents all but 1 of the incoming combat damage and consumes the effect.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if ev.amount > 0 {
        cx.prevent(ev, ev.amount - 1);
        cx.set_left(game, 0);
    }
    false
}
