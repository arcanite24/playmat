//! Nacatl War-Pride: "Whenever Nacatl War-Pride attacks, create X tokens that are copies of Nacatl War-Pride and
//! that are tapped and attacking, where X is the number of creatures defending player controls. Exile the tokens at
//! the beginning of the next end step."

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[Handler::effect("NacatlWarPride.NacatlWarPrideEffect", apply)];

/// Creates X tapped and attacking token copies of this permanent (where X is the number of creatures the defending
/// player controls), then schedules exiling them at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    let defender = game
        .obj(src)
        .attacking
        .or_else(|| {
            game.watch
                .attacked_players
                .iter()
                .rev()
                .find(|&&(id, z, _)| id == src && z == src_zcc)
                .map(|&(_, _, s)| s)
        });
    let Some(defender) = defender else { return Some(()) };
    let count = game
        .battlefield
        .iter()
        .filter(|&&o| game.obj(o).controller == defender && game.has_type(o, CardType::Creature))
        .count();
    if count == 0 {
        return Some(());
    }
    let def = if game.obj(src).zone == Zone::Battlefield && game.obj(src).zcc == src_zcc {
        game.obj(src).copiable()
    } else {
        game.obj(src).lki_def.clone().unwrap_or_else(|| game.obj(src).copiable())
    };
    let mut made = Vec::new();
    for _ in 0..count {
        for _ in 0..token_copies(game, you, &def) {
            let token_def = made_token(game, you, def.clone());
            let tok = game.create_obj(token_def, you, Zone::Library);
            {
                let o = game.obj_mut(tok);
                o.token = true;
                o.trigger_order = (1 << 32) + tok.0 as u64;
            }
            enter_battlefield(game, d, tok, you, false);
            if d.stopped() {
                return None;
            }
            let pw = choose_defender(game, d, you, defender)?;
            {
                let o = game.obj_mut(tok);
                o.tapped = true;
                o.attacking = Some(defender);
                o.attacking_pw = pw;
            }
            join_combat(game, tok);
            made.push(tok);
        }
    }
    if !made.is_empty() {
        let fixed: Vec<(ObjId, u32)> = made.into_iter().map(|t| (t, game.obj(t).zcc)).collect();
        let delayed = Delayed {
            rule: "At the beginning of the next end step, exile the tokens.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::ExileTargetEffect],
            source_zcc: src_zcc,
            fixed,
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step.push(StackItem {
            delayed: Some(Arc::new(delayed)),
            ..StackItem::spell(src, you)
        });
    }
    Some(())
}
