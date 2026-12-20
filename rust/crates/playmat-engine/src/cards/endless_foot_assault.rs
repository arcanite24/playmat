//! Endless Foot Assault: "Whenever you attack, for each opponent, create a 1/1 black Ninja creature token that's
//! tapped and attacking that player."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("EndlessFootAssault.EndlessFootAssaultEffect", apply).tokens(&["Ninja11Token"])];

/// creates a tapped and attacking Ninja token for each living opponent
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let token = &cx.tokens[0];
    let def = Arc::new(token.card());
    for opp in game.opponents_of(you) {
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
            let token_def = made_token(game, token_controller, def.clone());
            let id = game.create_obj(token_def, token_controller, Zone::Library);
            let o = game.obj_mut(id);
            o.token = true;
            o.tapped = true;
            o.trigger_order = (1 << 32) + id.0 as u64;
            enter_battlefield(game, d, id, token_controller, false);
            if d.stopped() {
                return None;
            }
            let pw = choose_defender(game, d, token_controller, opp)?;
            let o = game.obj_mut(id);
            o.tapped = true;
            o.attacking = Some(opp);
            o.attacking_pw = pw;
            join_combat(game, id);
        }
    }
    Some(())
}
