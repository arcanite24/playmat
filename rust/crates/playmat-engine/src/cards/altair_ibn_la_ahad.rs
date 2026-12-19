//! Altair Ibn-La'Ahad: "Whenever Altair Ibn-La'Ahad attacks, exile up to one target Assassin creature card from your
//! graveyard with a memory counter on it. Then for each creature card you own in exile with a memory counter on it,
//! create a tapped and attacking token that's a copy of it. Exile those tokens at end of combat."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("AltairIbnLaAhad.AltairIbnLaAhadExileEffect", exile_with_memory),
    Handler::effect("AltairIbnLaAhad.AltairIbnLaAhadTokenEffect", create_tokens),
];

/// Exiles the targeted Assassin creature card from your graveyard and puts a memory counter on it in exile.
fn exile_with_memory(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        game.obj_mut(card).add_counters("memory", 1);
    }
    Some(())
}

/// For each creature card you own in exile with a memory counter on it, creates a tapped and attacking token copy
/// and schedules a delayed trigger to exile those tokens at end of combat.
fn create_tokens(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| {
            let o = game.obj(c);
            o.owner == you && o.counter("memory") > 0 && game.has_type(c, CardType::Creature)
        })
        .collect();
    if cards.is_empty() {
        return Some(());
    }
    let mut made: Vec<(ObjId, u32)> = Vec::new();
    for card in cards {
        let tokens = token_copy_with(game, d, card, you, None, false);
        if d.stopped() {
            return None;
        }
        for id in tokens {
            if game.obj(id).zone == Zone::Battlefield {
                let defender = game.opponent(you);
                let pw = choose_defender(game, d, you, defender)?;
                let o = game.obj_mut(id);
                o.tapped = true;
                o.attacking = Some(defender);
                o.attacking_pw = pw;
                join_combat(game, id);
                made.push((id, game.obj(id).zcc));
            }
        }
    }
    if !made.is_empty() {
        let delayed = Delayed {
            rule: "At end of combat, exile those tokens.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::ExileTargetEffect],
            source_zcc: cx.source.1,
            fixed: made,
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_end_of_combat
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    }
    Some(())
}
