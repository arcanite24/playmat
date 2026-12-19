//! Helm of Kaldra: "{1}: If you control Equipment named Helm of Kaldra, Sword of Kaldra, and Shield of Kaldra,
//! create a legendary 4/4 colorless Avatar creature token named Kaldra and attach those Equipment to it."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("HelmOfKaldra.HelmOfKaldraEffect", apply).tokens(&["KaldraToken"])];

/// Returns true if `p` is an active Equipment controlled by `you` with the given card name.
fn is_named_equipment(game: &Game, you: Seat, p: ObjId, name: &str) -> bool {
    let o = game.obj(p);
    o.controller == you
        && !o.phased_out
        && game.has_subtype(p, "Equipment")
        && o.name().eq_ignore_ascii_case(name)
}

/// If you control Helm, Sword, and Shield of Kaldra, creates the Kaldra token and attaches those Equipment to it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let names = ["Helm of Kaldra", "Sword of Kaldra", "Shield of Kaldra"];
    let has_all = names
        .iter()
        .all(|name| game.battlefield.iter().copied().any(|p| is_named_equipment(game, you, p, name)));
    if !has_all {
        return Some(());
    }
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let before = game.objs.len();
    cx.create_tokens(game, d, token, 1);
    let made: Vec<ObjId> = (before..game.objs.len())
        .map(|i| ObjId(i as u32))
        .filter(|&o| game.obj(o).zone == Zone::Battlefield && game.obj(o).token)
        .collect();
    let perm = match made.len() {
        0 => return Some(()),
        1 => made[0],
        _ => {
            let chosen = choose_cards(game, d, you, &made, &made, 1, 1, "to equip")?;
            let Some(&p) = chosen.first() else {
                return Some(());
            };
            p
        }
    };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(perm).zcc;
    let equips: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| names.iter().any(|name| is_named_equipment(game, you, p, name)))
        .collect();
    for eq in equips {
        if eq != perm && game.obj(eq).zone == Zone::Battlefield && !game.protected_from(perm, eq) {
            game.attach_to(eq, perm, zcc);
        }
    }
    Some(())
}
