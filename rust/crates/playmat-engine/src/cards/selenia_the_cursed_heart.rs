//! Selenia, the Cursed Heart: "When Selenia dies, create a legendary black Aura Curse enchantment token named
//! Selenia's Curse attached to target opponent. The token has enchant player and 'If enchanted player would lose
//! life, they lose twice that much life instead.'"

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SeleniaTheCursedHeart.SeleniaTheCursedHeartEffect", apply).tokens(&["SeleniasCurseToken"]),
    Handler::replacement(
        "SeleniasCurseToken.SeleniasCurseTokenEffect",
        &[EventType::LoseLife],
        curse_applies,
        curse_replace,
    ),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let token = &cx.tokens[0];
    let def = Arc::new(token.card());
    let copies = token_copies(game, you, &def);
    for _ in 0..copies {
        token_image(game, token, cx.source_id());
        let token_def = made_token(game, you, def.clone());
        let id = game.create_obj(token_def, you, Zone::Library);
        let t = game.obj_mut(id);
        t.token = true;
        t.trigger_order = (1 << 32) + id.0 as u64;
        game.attach_to_player(id, opp);
        enter_battlefield(game, d, id, you, false);
        if game.obj(id).zone == Zone::Battlefield {
            game.attach_to_player(id, opp);
        }
    }
    Some(())
}

fn curse_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let o = game.obj(cx.source);
    o.zone == Zone::Battlefield && o.attached_to_player == Some(ev.player)
}

fn curse_replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_mul(2);
    false
}
