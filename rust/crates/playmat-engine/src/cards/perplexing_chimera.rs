//! Perplexing Chimera: "Whenever an opponent casts a spell, you may exchange control of Perplexing Chimera and that
//! spell. If you do, you may choose new targets for the spell."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "PerplexingChimera.PerplexingChimeraTriggeredAbility",
        "new SpellCastOpponentTriggeredAbility(Zone.BATTLEFIELD, new PerplexingChimeraControlExchangeEffect(), StaticFilters.FILTER_SPELL_A, true, SetTargetPointer.SPELL)",
        any_batch,
    ),
    Handler::effect("PerplexingChimera.PerplexingChimeraControlExchangeEffect", exchange),
];

/// Exchanges control of Perplexing Chimera and the opponent's spell on the stack, then lets this ability's controller
/// choose new targets for the spell (`PerplexingChimeraControlExchangeEffect.apply`).
fn exchange(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(at) = game.stack.iter().position(|s| s.card == spell && s.ability.is_none()) else {
        return Some(());
    };
    let spell_caster = game.stack[at].controller;
    Arc::make_mut(&mut game.stack)[at].controller = you;
    game.obj_mut(spell).controller = you;
    if log::kept(game) {
        let line = format!("{} got control of {} spell.", log::player(you), game.obj(spell).name());
        log::inform(game, line);
    }
    if !choose_new_targets(game, d, at, you, false) {
        return None;
    }
    let chimera = cx.source_id();
    let before = game.obj(chimera).controller;
    if spell_caster != before {
        let zcc = game.obj(chimera).zcc;
        game.control_changes.push(ControlChange {
            target: chimera,
            zcc,
            to: spell_caster,
            before,
            until: ControlUntil::Forever,
        });
        set_controller(game, chimera, spell_caster);
        refresh_control(game);
    }
    Some(())
}
