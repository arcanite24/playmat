//! Springheart Nantuko: "Landfall - Whenever a land you control enters, you may pay {1}{G} if this permanent is
//! attached to a creature you control. If you do, create a token that's a copy of that creature. If you didn't create
//! a token this way, create a 1/1 green Insect creature token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("SpringheartNantuko.SpringheartNantukoEffect", apply).tokens(&["InsectToken"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if cx.source_on_battlefield(game) {
        if let Some(attached) = game.attached(cx.source_id()) {
            if game.obj(attached).zone == Zone::Battlefield
                && game.obj(attached).controller == you
                && game.has_type(attached, CardType::Creature)
            {
                let msg = format!("Pay {{1}}{{G}} to make a copy of {}?", log::object(game, attached));
                if choose_use(game, d, you, &msg)? {
                    if let Ok(cost) = crate::card::ManaCost::parse("{1}{G}") {
                        if pay_mana(game, d, you, &cost) {
                            let made = token_copy_with(game, d, attached, you, None, false);
                            if !made.is_empty() {
                                return Some(());
                            }
                        }
                    }
                }
            }
        }
    }
    cx.create_tokens(game, d, &cx.tokens[0], 1);
    Some(())
}
