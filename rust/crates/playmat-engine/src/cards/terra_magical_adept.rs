//! Terra, Magical Adept // Esper Terra: chapters I, II, III create a token copy of target nonlegendary enchantment
//! you control. It gains haste. If it's a Saga, put up to three lore counters on it. Sacrifice it at the beginning
//! of your next end step.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TerraMagicalAdept.EsperTerraEffect", apply)];

/// Creates a token copy of target nonlegendary enchantment you control, grants it haste indefinitely, optionally
/// puts 0 to 3 lore counters on it if it's a Saga, and schedules its sacrifice at the beginning of your next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let made = token_copy_modified(game, d, target, you, 1, &|_: &mut CardDef| {});
    if d.stopped() {
        return None;
    }
    for &tok in &made {
        if game.obj(tok).zone != Zone::Battlefield {
            continue;
        }
        let zcc = game.obj(tok).zcc;
        Arc::make_mut(&mut game.grants).push(Grant {
            target: tok,
            zcc,
            ability: AbilityDef::HasteAbility,
            until_end_of_turn: false,
            until_turn_of: None,
        });
        if game.has_subtype(tok, "Saga") {
            let amount = loop {
                match ask(game, d, you, &Query::Amount { min: 0, max: 3 }) {
                    Answer::Int(n) if (0..=3).contains(&n) => break n,
                    Answer::Stop => return None,
                    _ => {}
                }
                if d.stopped() {
                    return None;
                }
            };
            if amount > 0 {
                add_counters_by(game, tok, "lore", amount, Some(you));
            }
        }
    }
    let delayed = Delayed {
        rule: "At the beginning of your next end step, sacrifice the token copies.".into(),
        sacrifice: made.iter().map(|t| (*t, game.obj(*t).zcc)).collect(),
        warp_exile: Vec::new(),
        effects: Vec::new(),
        source_zcc: 0,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_your_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
