//! Zektar Shrine Expedition: "Remove three quest counters from Zektar Shrine Expedition and sacrifice it: Create a 7/1
//! red Elemental creature token with trample and haste. Exile it at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ZektarShrineExpedition.ZektarShrineExpeditionEffect", apply)
        .tokens(&["RedElementalTrampleHasteToken"]),
];

/// Creates a 7/1 red Elemental token with trample and haste and schedules a delayed trigger to exile it at the next
/// end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let you = cx.controller();
    let src = cx.source_id();
    let def = Arc::new(token.card());
    let mut token_controller = you;
    let mut n = token_copies(game, you, &def) as i32;
    if n > 0 && cards::any_replacement(game, cards::EventType::CreateToken) {
        let mut ev = cards::Event {
            amount: n,
            target: Some(src),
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
        created.push((id, game.obj(id).zcc));
    }
    if !created.is_empty() {
        let delayed = Delayed {
            rule: "At the beginning of the next end step, exile those tokens.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::ExileTargetEffect],
            source_zcc: 0,
            fixed: created,
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    }
    Some(())
}
