//! Wizard's Spellbook:
//! "{T}: Exile target instant or sorcery card from a graveyard. Roll a d20. Activate only as a sorcery.
//! 1-9 | Copy that card. You may cast the copy.
//! 10-19 | Copy that card. You may cast the copy by paying {1} rather than paying its mana cost.
//! 20 | Copy each card exiled with Wizard's Spellbook. You may cast any number of the copies without paying their mana
//! costs."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("WizardsSpellbook.WizardsSpellbookEffect", apply).args(&["text"]),
];

/// Exiles the targeted card into this permanent's exile zone, then copies and optionally casts it (or, on level 3,
/// copies every card exiled with this permanent and offers to cast any number without paying their mana costs).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(level) = cx.arg_int(0) else { return Some(()) };
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let (src, zcc) = cx.source;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        game.exiled_for_source.push((src, zcc, card));
    }
    if level < 3 {
        let def = game.obj(card).def.clone();
        let copy = game.create_obj(def.clone(), you, Zone::Exile);
        Arc::make_mut(&mut game.exile).push(copy);
        game.obj_mut(copy).token = true;
        let msg = if level == 1 {
            format!("Cast {}?", def.name)
        } else {
            format!("Cast {} by paying {{1}}?", def.name)
        };
        if !choose_use(game, d, you, &msg)? {
            return Some(());
        }
        let before = game.clone();
        if level == 2 {
            game.cast_permit = Some((
                copy,
                PlayWay {
                    mana: Some(ManaCost { generic: 1, text: "{1}".into(), ..Default::default() }),
                    costs: Vec::new(),
                },
            ));
        }
        let ok = cast_with(game, d, you, copy, false);
        game.cast_permit = None;
        if !ok {
            *game = before;
        }
        if d.stopped() {
            return None;
        }
        return Some(());
    }
    let exiled: Vec<ObjId> = game
        .exiled_for_source
        .iter()
        .filter(|(s, z, c)| *s == src && *z == zcc && game.obj(*c).zone == Zone::Exile)
        .map(|(_, _, c)| *c)
        .collect();
    if exiled.is_empty() {
        return Some(());
    }
    let mut copies: Vec<ObjId> = Vec::new();
    for c in exiled {
        let def = game.obj(c).def.clone();
        let copy = game.create_obj(def, you, Zone::Exile);
        Arc::make_mut(&mut game.exile).push(copy);
        game.obj_mut(copy).token = true;
        copies.push(copy);
    }
    while !copies.is_empty() {
        for &copy in &copies {
            let name = game.obj(copy).def.name.clone();
            let msg = format!("Cast {} without paying its mana cost?", name);
            if !choose_use(game, d, you, &msg)? {
                continue;
            }
            cast_free(game, d, you, copy);
            if d.stopped() {
                return None;
            }
        }
        if !choose_use(game, d, you, "Continue casting exiled cards?")? {
            break;
        }
        copies.retain(|c| game.obj(*c).zone == Zone::Exile);
    }
    Some(())
}
