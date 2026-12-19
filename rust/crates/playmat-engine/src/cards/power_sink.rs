//! Power Sink: "Counter target spell unless its controller pays {X}. If that player doesn't, they tap all lands with
//! mana abilities they control and lose all unspent mana."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PowerSink.PowerSinkCounterUnlessPaysEffect", apply)];

/// Counters target spell unless its controller pays {X}; if they don't, taps all lands with mana abilities they control
/// and empties their mana pool.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Stack {
        return Some(());
    }
    let spell_ctrl = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == target && i.ability.is_none())
        .map(|i| i.controller)
        .unwrap_or_else(|| game.obj(target).controller);
    let amount = cx.item.x.max(0);
    if amount <= 0 {
        return Some(());
    }
    let cost = ManaCost { generic: amount as u32, ..ManaCost::default() };
    let msg = format!("Pay {{{amount}}} to prevent?");
    let mut paid = false;
    if choose_use(game, d, spell_ctrl, &msg)? {
        paid = pay_mana(game, d, spell_ctrl, &cost);
        if d.stopped() {
            return None;
        }
    }
    if paid {
        log::inform(game, format!("{}: additional cost was paid", game.obj(cx.source_id()).name()));
        return Some(());
    }
    log::inform(
        game,
        format!(
            "{}: additional cost wasn't paid - countering {}",
            game.obj(cx.source_id()).name(),
            game.obj(target).name()
        ),
    );
    if game.obj(target).zone == Zone::Stack && !cant_be_countered(game, target) {
        note_countered(game, target, cx.source_id(), cx.controller());
        Arc::make_mut(&mut game.stack).retain(|i| i.card != target || i.ability.is_some() || i.delayed.is_some());
        game.move_to(target, Zone::Graveyard);
    }
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| game.obj(*id).controller == spell_ctrl && game.has_type(*id, CardType::Land))
        .collect();
    for land in lands {
        if game.obj(land).zone == Zone::Battlefield && has_mana_ability_now(game, spell_ctrl, land) {
            tap(game, land);
        }
    }
    let p = game.player_mut(spell_ctrl);
    p.mana_pool = Mana::default();
    p.combat_red = 0;
    p.conditional_pool.clear();
    p.mana_stock = Mana::default();
    p.eot_mana = Mana::default();
    p.pool_units.clear();
    Some(())
}
