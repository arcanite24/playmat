//! Goldwardens' Gambit: "Affinity for Equipment. Create five 2/2 red Rebel creature tokens. They gain haste until end
//! of turn. For each of those tokens, you may attach an Equipment you control to it."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("GoldwardensGambit.GoldwardensGambitEffect", apply).tokens(&["RebelRedToken"])];

/// Creates five Rebel tokens with haste until end of turn, then optionally attaches an Equipment you control to each.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let before = game.objs.len();
    cx.create_tokens(game, d, &cx.tokens[0], 5);
    if d.stopped() {
        return None;
    }
    let made: Vec<ObjId> = (before..game.objs.len())
        .map(|i| ObjId(i as u32))
        .filter(|&o| game.obj(o).token && game.obj(o).zone == Zone::Battlefield && game.obj(o).controller == you)
        .collect();
    if !made.is_empty() {
        let haste = EffectDef::GainAbilityTargetEffect {
            ability: Box::new(AbilityDef::HasteAbility),
            duration: crate::card::Duration::EndOfTurn,
        };
        cx.run_on(game, d, &[haste], made.iter().copied().map(Target::Obj).collect());
    }
    let has_equipment =
        game.battlefield.iter().any(|&e| game.obj(e).controller == you && game.has_subtype(e, "Equipment"));
    if !has_equipment {
        return Some(());
    }
    for token_id in made {
        if game.obj(token_id).zone != Zone::Battlefield {
            continue;
        }
        let message = format!("Attach an equipment you control to {}?", log::object(game, token_id));
        if !choose_use(game, d, you, &message)? {
            continue;
        }
        let equipment: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&e| game.obj(e).controller == you && game.has_subtype(e, "Equipment"))
            .collect();
        let chosen = choose_cards(game, d, you, &equipment, &equipment, 0, 1, "Equipment you control")?;
        if let Some(&eq) = chosen.first() {
            if game.obj(eq).zone == Zone::Battlefield
                && game.obj(token_id).zone == Zone::Battlefield
                && game.attached(eq) != Some(token_id)
            {
                let zcc = game.obj(token_id).zcc;
                game.attach_to(eq, token_id, zcc);
            }
        }
    }
    Some(())
}
