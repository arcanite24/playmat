//! Evershrike: "{X}{W/B}{W/B}: Return Evershrike from your graveyard to the battlefield. You may put an Aura card
//! with mana value X or less from your hand onto the battlefield attached to it. If you don't, exile Evershrike."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Evershrike.EvershrikeEffect", apply)];

/// Whether `aura` can legally enchant `target`.
fn aura_can_enchant(game: &Game, aura: ObjId, you: Seat, target: ObjId) -> bool {
    if !game.has_subtype(aura, "Aura") {
        return false;
    }
    if game.obj(target).zone == Zone::Battlefield && game.protected_from(target, aura) {
        return false;
    }
    let Some(tdef) = game.obj(aura).def.spell.targets.first() else {
        return false;
    };
    match tdef {
        TargetDef::TargetPermanent { filter, .. } | TargetDef::TargetPermanentOrPlayer { filter, .. } => {
            game.filter_matches(filter, you, Some(aura), target)
        }
        _ => false,
    }
}

/// Returns Evershrike to the battlefield, optionally attaches an Aura with MV <= X from hand, else exiles Evershrike.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let x = cx.item.x;
    enter_battlefield(game, d, src, you, false);
    if d.stopped() {
        return None;
    }
    if game.obj(src).zone != Zone::Battlefield {
        if game.obj(src).zone != Zone::Exile {
            game.move_to(src, Zone::Exile);
        }
        return Some(());
    }
    let mut exile_source = true;
    let hand = game.player(you).hand.clone();
    let auras: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|&c| game.obj(c).def.mana_value() as i32 <= x && aura_can_enchant(game, c, you, src))
        .collect();
    let name = game.obj(src).name().to_string();
    if !auras.is_empty()
        && choose_use(
            game,
            d,
            you,
            &format!("Put an Aura card from your hand onto the battlefield attached to {name}?"),
        )?
    {
        let chosen = choose_cards(
            game,
            d,
            you,
            &hand,
            &auras,
            1,
            1,
            "Aura card with mana value X or less from your hand",
        )?;
        if let Some(&aura) = chosen.first() {
            if game.obj(aura).zone == Zone::Hand && game.obj(src).zone == Zone::Battlefield {
                let src_zcc = game.obj(src).zcc;
                game.attach_entering = Some((aura, src, src_zcc));
                enter_battlefield(game, d, aura, you, false);
                if game.attach_entering.is_some_and(|(a, _, _)| a == aura) {
                    game.attach_entering = None;
                }
                if d.stopped() {
                    return None;
                }
                exile_source = false;
            }
        }
    }
    if exile_source && game.obj(src).zone == Zone::Battlefield {
        game.move_to(src, Zone::Exile);
    }
    Some(())
}
