//! Geist of Saint Traft: "Whenever Geist of Saint Traft attacks, create a 4/4 white Angel creature token with flying
//! that's tapped and attacking. Exile that token at end of combat."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("GeistOfSaintTraft.GeistOfSaintTraftEffect", apply).tokens(&["AngelToken"])];

/// Creates a 4/4 white Angel token with flying tapped and attacking, then schedules a delayed triggered ability to
/// exile that token at end of combat.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let def = Arc::new(token.card());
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
    let mut created = Vec::new();
    for _ in 0..n {
        let token_def = made_token(game, token_controller, def.clone());
        let id = game.create_obj(token_def, token_controller, Zone::Library);
        {
            let o = game.obj_mut(id);
            o.token = true;
            o.tapped = true;
            o.trigger_order = (1 << 32) + id.0 as u64;
        }
        enter_battlefield(game, d, id, token_controller, false);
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
        created.push((id, game.obj(id).zcc));
    }
    if !created.is_empty() {
        let delayed = Delayed {
            rule: "At end of combat, exile those tokens.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::ExileTargetEffect],
            source_zcc: cx.source.1,
            fixed: created,
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_end_of_combat
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    }
    Some(())
}
