//! Spellweaver Volute: "Enchant instant card in a graveyard. Whenever you cast a sorcery spell, copy the enchanted
//! instant card. You may cast the copy without paying its mana cost. If you do, exile the enchanted card and attach
//! Spellweaver Volute to another instant card in a graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SpellweaverVolute.SpellweaverVoluteEffect", apply)];

/// Optionally copies the enchanted instant card in a graveyard and casts the copy for free; if chosen to cast,
/// exiles the enchanted card and attaches Spellweaver Volute to another instant card in a graveyard if one exists.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some((enchanted, enc_zcc)) = game.obj(src).attached_to else {
        return Some(());
    };
    if game.obj(enchanted).zone != Zone::Graveyard || game.obj(enchanted).zcc != enc_zcc {
        return Some(());
    }
    let name = game.obj(enchanted).name().to_string();
    if !choose_use(game, d, you, &format!("Create a copy of {name}?"))? {
        return Some(());
    }
    let def = game.obj(enchanted).def.clone();
    let copy = game.create_obj(def, you, Zone::Exile);
    Arc::make_mut(&mut game.exile).push(copy);
    game.obj_mut(copy).token = true;
    if !choose_use(game, d, you, "Cast the copied card without paying mana cost?")? {
        Arc::make_mut(&mut game.exile).retain(|&x| x != copy);
        return Some(());
    }
    let cast_ok = cast_free(game, d, you, copy);
    if d.stopped() {
        return None;
    }
    if !cast_ok {
        Arc::make_mut(&mut game.exile).retain(|&x| x != copy);
    }
    if game.obj(enchanted).zone == Zone::Graveyard && game.obj(enchanted).zcc == enc_zcc {
        game.move_to(enchanted, Zone::Exile);
    }
    if game.obj(enchanted).zone != Zone::Exile || !cx.source_on_battlefield(game) {
        return Some(());
    }
    let mut pool: Vec<ObjId> = Vec::new();
    for s in 0..game.seats() {
        for &c in &game.player(s).graveyard {
            if c != enchanted && game.has_type(c, CardType::Instant) {
                pool.push(c);
            }
        }
    }
    if pool.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &pool, &pool, 1, 1, "instant card in a graveyard")?;
    if let Some(&new_target) = chosen.first() {
        if game.obj(new_target).zone == Zone::Graveyard && cx.source_on_battlefield(game) {
            let new_zcc = game.obj(new_target).zcc;
            game.attach_to(src, new_target, new_zcc);
        }
    }
    Some(())
}
