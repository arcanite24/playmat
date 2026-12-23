//! Zethi, Arcane Blademaster: "When Zethi, Arcane Blademaster enters, exile up to X target instant cards from your
//! graveyard, where X is the number of times Zethi was kicked. Put a kick counter on each of them."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ZethiArcaneBlademaster.ZethiArcaneBlademasterExileEffect", apply),
    Handler::effect("ZethiArcaneBlademaster.ZethiArcaneBlademasterCastEffect", copy_and_cast),
];

/// Exiles the targeted instant cards from your graveyard, then puts a kick counter on each card exiled this way.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let cards = cx.objs(0);
    if cards.is_empty() {
        return Some(());
    }
    let you = cx.controller();
    let mut exiled = Vec::new();
    for c in cards {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Exile);
            if game.obj(c).zone == Zone::Exile {
                exiled.push(c);
            }
        }
    }
    for c in exiled {
        add_counters_by(game, c, "kick", 1, Some(you));
    }
    Some(())
}

fn copy_and_cast(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.owner == you && o.counter("kick") > 0
        })
        .collect();
    if cards.is_empty() {
        return Some(());
    }
    let mut copies = Vec::new();
    for card in cards {
        let def = game.obj(card).def.clone();
        let copy = game.create_obj(def, you, Zone::Exile);
        Arc::make_mut(&mut game.exile).push(copy);
        game.obj_mut(copy).token = true;
        copies.push(copy);
    }
    let mut already_cast = Vec::new();
    loop {
        for &copy in &copies {
            if already_cast.contains(&copy) {
                continue;
            }
            let msg = format!("Cast the copied card? {}", log::object(game, copy));
            if !choose_use(game, d, you, &msg)? {
                continue;
            }
            already_cast.push(copy);
            cast_allowed(game, d, you, copy);
            if d.stopped() {
                return None;
            }
        }
        if !choose_use(game, d, you, "Do you wish to continue casting?")? {
            break;
        }
    }
    Some(())
}
