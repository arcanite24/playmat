//! Hornet Cannon: "{3}, {T}: Create a 1/1 colorless Insect artifact creature token with flying and haste named
//! Hornet. Destroy it at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HornetCannon.HornetCannonEffect", apply).tokens(&["HornetToken"])];

/// Creates a Hornet token and schedules a delayed trigger to destroy it at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let controller = cx.controller();
    let src = cx.source_id();
    let def = Arc::new(token.card());
    let mut token_controller = controller;
    let mut n = token_copies(game, controller, &def) as i32;
    if n > 0 && cards::any_replacement(game, cards::EventType::CreateToken) {
        let mut ev = cards::Event {
            amount: n,
            target: Some(src),
            combat: def.is(crate::card::CardType::Creature),
            ..cards::Event::new(cards::EventType::CreateToken, controller)
        };
        if cards::replace_event(game, &mut ev, 0) {
            n = 0;
        } else {
            n = ev.amount.max(0);
            token_controller = ev.player;
        }
    }
    if n > 0 {
        token_image(game, token, src);
    }
    let mut created = Vec::new();
    for _ in 0..n {
        let token_def = made_token(game, token_controller, def.clone());
        let id = game.create_obj(token_def, token_controller, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        enter_battlefield(game, d, id, token_controller, false);
        if d.stopped() {
            return None;
        }
        if game.obj(id).zone == Zone::Battlefield {
            created.push((id, game.obj(id).zcc));
        }
    }
    for (id, zcc) in created {
        let delayed = crate::state::Delayed {
            rule: "At the beginning of the next end step, destroy target permanent.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::DestroyTargetEffect],
            source_zcc: cx.source.1,
            fixed: vec![(id, zcc)],
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, controller) });
    }
    Some(())
}
