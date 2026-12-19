//! Scattering Stroke: "Counter target spell. Clash with an opponent. If you win, at the beginning of your next main
//! phase, you may add an amount of {C} equal to that spell's mana value."

use super::*;

const ADD_MANA: &str = "ScatteringStroke.AddColorlessManaEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ScatteringStroke.ScatteringStrokeEffect", apply),
    Handler::effect(ADD_MANA, add_mana),
];

/// Counters the targeted spell, clashes with an opponent, and if won schedules a delayed trigger at the beginning of
/// your next main phase to optionally add colorless mana equal to that spell's mana value.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let mv = game.obj(spell).def.mana_value() as i32;
    if !cant_be_countered(game, spell) {
        note_countered(game, spell, cx.source_id(), you);
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }
    let (won, _) = do_clash(game, d, you, cx.source)?;
    if won {
        let effect: EffectDef = serde_json::from_value(serde_json::json!({
            "class": "CardEffect",
            "handler": ADD_MANA,
            "args": [mv.to_string()],
        }))
        .ok()?;
        let rule = format!("At the beginning of your next main phase, you may add {}.", "{C}".repeat(mv.max(0) as usize));
        next_main_delayed(game, cx.source, you, vec![effect], rule, "main");
    }
    Some(())
}

/// Optional delayed effect adding `{C}` equal to the countered spell's mana value.
fn add_mana(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let amount = cx.arg_int(0).unwrap_or(0).max(0) as u32;
    if amount == 0 {
        return Some(());
    }
    let msg = format!("Add {amount} colorless mana to your mana pool?");
    if choose_use(game, d, you, &msg)? {
        game.player_mut(you).mana_pool.colorless += amount;
    }
    Some(())
}
