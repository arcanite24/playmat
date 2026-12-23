//! Smoke Spirits' Aid: "For each of up to X target creatures, create a red Aura enchantment token named Smoke Blessing
//! attached to that creature. Those tokens have enchant creature and 'When enchanted creature dies, it deals 1 damage to
//! its controller and you create a Treasure token.'"

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SmokeSpiritsAid.SmokeSpiritsAidEffect", apply).tokens(&["SmokeBlessingToken"]),
    Handler::effect("SmokeBlessingToken.SmokeBlessingTokenEffect", smoke_blessing_dies)
        .tokens(&["TreasureToken"]),
];

/// Smoke Blessing: "When enchanted creature dies, it deals 1 damage to its controller and you create a Treasure token."
fn smoke_blessing_dies(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = game.obj(cx.source_id());
    let attached = if src.zone == Zone::Battlefield { src.attached_to } else { src.lki_attached_to };
    if let Some((creature, _zcc)) = attached {
        let controller = game.obj(creature).controller;
        deal_damage(game, creature, Target::Player(controller), 1, false);
    }
    if let Some(treasure) = cx.tokens.first() {
        cx.create_tokens(game, d, treasure, 1);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}

/// Creates a Smoke Blessing Aura token attached to each target creature still on the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let def = Arc::new(token.card());
    for target_id in cx.objs(0) {
        if game.obj(target_id).zone != Zone::Battlefield {
            continue;
        }
        let mut token_controller = you;
        let mut n = token_copies(game, you, &def) as i32;
        if n > 0 && cards::any_replacement(game, cards::EventType::CreateToken) {
            let mut ev = cards::Event {
                amount: n,
                target: Some(cx.source_id()),
                combat: def.is(CardType::Creature),
                ..cards::Event::new(cards::EventType::CreateToken, you)
            };
            if cards::replace_event(game, &mut ev, 0) {
                n = 0;
            } else {
                n = ev.amount.max(0);
                token_controller = ev.player;
            }
        }
        if n > 0 {
            token_image(game, token, cx.source_id());
        }
        for _ in 0..n {
            let target_zcc = game.obj(target_id).zcc;
            let token_def = made_token(game, token_controller, def.clone());
            let id = game.create_obj(token_def, token_controller, Zone::Library);
            let o = game.obj_mut(id);
            o.token = true;
            o.trigger_order = (1 << 32) + id.0 as u64;
            game.attach_entering = Some((id, target_id, target_zcc));
            enter_battlefield(game, d, id, token_controller, false);
            if game.attach_entering.is_some_and(|(a, _, _)| a == id) {
                game.attach_entering = None;
            }
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
