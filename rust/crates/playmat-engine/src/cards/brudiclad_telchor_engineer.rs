//! Brudiclad, Telchor Engineer: "At the beginning of combat on your turn, create a 2/1 blue Phyrexian Myr artifact
//! creature token. Then you may choose a token you control. If you do, each other token you control becomes a copy of
//! that token."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "BrudicladTelchorEngineer.BrudicladTelchorEngineerEffect",
    apply,
)
.tokens(&["BrudicladTelchorMyrToken"])];

/// Creates a 2/1 blue Phyrexian Myr artifact creature token, then optionally copies one token you control onto each
/// other token you control with permanent duration.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    cx.create_tokens(game, d, token, 1);
    if !choose_use(game, d, you, "Select a token to copy?")? {
        return Some(());
    }
    let tokens: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            let ob = game.obj(o);
            ob.controller == you && ob.token && !ob.phased_out
        })
        .collect();
    let chosen = choose_cards(game, d, you, &tokens, &tokens, 0, 1, "token you control")?;
    let Some(&from) = chosen.first() else {
        return Some(());
    };
    if game.obj(from).zone != Zone::Battlefield {
        return Some(());
    }
    let copy = Arc::new((*game.obj(from).copiable()).clone());
    let others: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            let ob = game.obj(o);
            o != from && ob.controller == you && ob.token && !ob.phased_out
        })
        .collect();
    for to in others {
        let o = game.obj_mut(to);
        if o.printed_def.is_none() {
            o.printed_def = Some(o.def.clone());
        }
        o.copied_def = Some(copy.clone());
        o.def = copy.clone();
    }
    Some(())
}
