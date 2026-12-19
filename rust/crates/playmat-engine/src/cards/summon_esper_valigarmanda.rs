//! Summon: Esper Valigarmanda:
//! - I: "Exile an instant or sorcery card from each graveyard."
//! - II, III, IV: "Add {R} for each lore counter on this Saga. You may cast an instant or sorcery card exiled with
//!   this Saga, and mana of any type can be spent to cast that spell."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SummonEsperValigarmanda.SummonEsperValigarmandaExileEffect", apply_exile),
    Handler::effect("SummonEsperValigarmanda.SummonEsperValigarmandaCastEffect", apply_cast),
];

/// Exiles one instant or sorcery card of the controller's choice from each graveyard, tagged with this Saga.
fn apply_exile(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let mut to_exile = Vec::new();
    for offset in 0..n {
        let p = (you + offset) % n;
        if game.player(p).lost {
            continue;
        }
        let gy = game.player(p).graveyard.clone();
        let possible: Vec<ObjId> = gy
            .iter()
            .copied()
            .filter(|&c| game.has_type(c, CardType::Instant) || game.has_type(c, CardType::Sorcery))
            .collect();
        if possible.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, you, &gy, &possible, 1, 1, "exile")?;
        if let Some(&card) = chosen.first() {
            to_exile.push(card);
        }
    }
    for card in to_exile {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            game.obj_mut(card).exiled_with = Some(cx.source);
        }
    }
    Some(())
}

/// Adds {R} for each lore counter on this Saga, then lets the controller choose an instant or sorcery card exiled
/// with it and optionally cast it using mana of any type.
fn apply_cast(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let count = game.obj(src).counter("lore").max(0);
    if count > 0 {
        game.player_mut(you).mana_pool.colored[Color::R.index()] += count as u32;
    }
    let possible: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| {
            game.obj(c).exiled_with == Some(cx.source)
                && (game.has_type(c, CardType::Instant) || game.has_type(c, CardType::Sorcery))
        })
        .collect();
    let chosen = choose_cards(game, d, you, &possible, &possible, 0, 1, "")?;
    let Some(&card) = chosen.first() else { return Some(()) };
    cx.run_on(
        game,
        d,
        &[EffectDef::MayCastTargetCardEffect { any_mana: true, free: false, then_exile: false }],
        vec![Target::Obj(card)],
    );
    if d.stopped() {
        return None;
    }
    Some(())
}
