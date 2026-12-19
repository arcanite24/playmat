//! Nahiri, the Lithomancer: "+2: Create a 1/1 white Kor Soldier creature token. You may attach an Equipment you
//! control to it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "NahiriTheLithomancer.NahiriTheLithomancerFirstAbilityEffect",
    apply,
)
.tokens(&["KorSoldierToken"])];

/// Creates a 1/1 white Kor Soldier token, then optionally attaches an Equipment you control to it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(token_def) = cx.tokens.first() else { return Some(()) };
    let before: Vec<ObjId> = game.battlefield.iter().copied().collect();
    cx.create_tokens(game, d, token_def, 1);
    if d.stopped() {
        return None;
    }
    let created: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|id| !before.contains(id) && game.obj(*id).token).collect();
    for tok in created {
        if game.obj(tok).zone != Zone::Battlefield {
            continue;
        }
        let equips: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| game.obj(o).controller == you && game.has_subtype(o, "Equipment"))
            .collect();
        if equips.is_empty() {
            continue;
        }
        let message = format!("Attach an Equipment you control to the created {}?", log::object(game, tok));
        if !choose_use(game, d, you, &message)? {
            continue;
        }
        let chosen = choose_cards(game, d, you, &equips, &equips, 0, 1, "")?;
        if let Some(&eq) = chosen.first() {
            if game.obj(eq).zone == Zone::Battlefield && game.obj(tok).zone == Zone::Battlefield {
                let zcc = game.obj(tok).zcc;
                game.attach_to(eq, tok, zcc);
            }
        }
    }
    Some(())
}
