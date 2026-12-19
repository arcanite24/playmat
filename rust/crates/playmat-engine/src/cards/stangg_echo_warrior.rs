//! Stangg, Echo Warrior: "Whenever Stangg, Echo Warrior attacks, create Stangg Twin, a legendary 3/4 red and green
//! Human Warrior creature token. It enters the battlefield tapped and attacking. For each Aura and Equipment attached
//! to Stangg, create a token that's a copy of it attached to Stangg Twin. Sacrifice all tokens created this way at the
//! beginning of the next end step."

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("StanggEchoWarrior.StanggEchoWarriorEffect", apply).tokens(&["StanggTwinToken"]),
];

/// Creates Stangg Twin tapped and attacking, copies each Aura and Equipment attached to the source attached to the
/// twin, and schedules a delayed trigger to sacrifice all created tokens at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(twin_token) = cx.tokens.first() else {
        return Some(());
    };
    let twin_def = Arc::new(twin_token.card());
    let twin_count = token_copies(game, you, &twin_def);
    if twin_count > 0 {
        token_image(game, twin_token, src);
    }
    let mut created_twins: Vec<ObjId> = Vec::new();
    let mut to_sacrifice: Vec<(ObjId, u32)> = Vec::new();
    for _ in 0..twin_count {
        let token_def = made_token(game, you, twin_def.clone());
        let id = game.create_obj(token_def, you, Zone::Library);
        {
            let o = game.obj_mut(id);
            o.token = true;
            o.tapped = true;
            o.trigger_order = (1 << 32) + id.0 as u64;
        }
        enter_battlefield(game, d, id, you, false);
        if d.stopped() {
            return None;
        }
        let defender = game.opponent(you);
        let pw = choose_defender(game, d, you, defender)?;
        {
            let o = game.obj_mut(id);
            o.tapped = true;
            o.attacking = Some(defender);
            o.attacking_pw = pw;
        }
        join_combat(game, id);
        if game.obj(id).zone == Zone::Battlefield {
            created_twins.push(id);
            to_sacrifice.push((id, game.obj(id).zcc));
        }
    }
    let attachments: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            game.obj(p).attached_to == Some(cx.source)
                && (game.has_subtype(p, "Aura") || game.has_subtype(p, "Equipment"))
        })
        .collect();
    for twin in created_twins {
        if game.obj(twin).zone != Zone::Battlefield {
            continue;
        }
        let twin_zcc = game.obj(twin).zcc;
        for &att in &attachments {
            let copy_def = game.obj(att).copiable();
            let count = token_copies(game, you, &copy_def);
            for _ in 0..count {
                let token_def = made_token(game, you, copy_def.clone());
                let id = game.create_obj(token_def, you, Zone::Library);
                {
                    let o = game.obj_mut(id);
                    o.token = true;
                    o.trigger_order = (1 << 32) + id.0 as u64;
                }
                game.attach_entering = Some((id, twin, twin_zcc));
                enter_battlefield(game, d, id, you, false);
                if game.attach_entering.is_some_and(|(a, _, _)| a == id) {
                    game.attach_entering = None;
                }
                if d.stopped() {
                    return None;
                }
                if game.obj(id).zone == Zone::Battlefield {
                    to_sacrifice.push((id, game.obj(id).zcc));
                }
            }
        }
    }
    let delayed = Delayed {
        rule: "At the beginning of the next end step, that permanent's controller sacrifices it.".into(),
        sacrifice: to_sacrifice,
        warp_exile: Vec::new(),
        effects: Vec::new(),
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}
