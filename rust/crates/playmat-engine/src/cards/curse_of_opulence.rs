//! Curse of Opulence: "Whenever enchanted player is attacked, create a Gold token. Each opponent attacking that player
//! does the same."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("CurseOfOpulence.CurseOfOpulenceEffect", apply).tokens(&["GoldToken"])];

/// Controller and each opponent with an attacker declared against the enchanted player each create a Gold token.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = game.obj(cx.source_id());
    let enchanted = if src.zone == Zone::Battlefield {
        src.attached_to_player
    } else {
        src.lki_attached_to_player
    };
    let Some(enchanted) = enchanted else { return Some(()) };

    let opps = game.opponents_of(you);
    let mut players: Vec<Seat> = vec![you];
    for &b in game.battlefield.iter() {
        let ob = game.obj(b);
        if !ob.phased_out
            && ob.attacking == Some(enchanted)
            && ob.attacking_pw.is_none()
            && opps.contains(&ob.controller)
            && !players.contains(&ob.controller)
        {
            players.push(ob.controller);
        }
    }

    let token_effect = EffectDef::CreateTokenEffect {
        token: cx.tokens[0].clone(),
        amount: crate::card::Amount::Fixed(1),
        tapped_and_attacking: false,
        tapped: false,
        attacking: false,
        sacrifice_at_end_of_combat: false,
        sacrifice_at_next_end_step: false,
        haste_until_end_of_turn: false,
        also: None,
        additional_tokens: Vec::new(),
        attach_source: None,
    };
    for p in players {
        cx.run_as(game, d, std::slice::from_ref(&token_effect), p);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
