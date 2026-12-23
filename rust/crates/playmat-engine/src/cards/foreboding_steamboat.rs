//! Foreboding Steamboat: "When Foreboding Steamboat enters, each player chooses two nontoken, non-Vehicle creatures
//! they control. Exile them until Foreboding Steamboat leaves the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ForebodingSteamboat.ForebodingSteamboatExileEffect", apply),
    Handler::effect("ForebodingSteamboat.ForebodingSteamboatInvestigateEffect", investigate_effect)
        .effects(&["new InvestigateEffect()"]),
];

/// Each player chooses two nontoken, non-Vehicle creatures they control (or all of them if they control two or
/// fewer), and exiles them until Foreboding Steamboat leaves the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let controller = cx.controller();
    let seats = game.seats();
    let rule = item_rule(game, cx.item);
    let mut to_exile: Vec<ObjId> = Vec::new();
    for k in 0..seats {
        let p = (controller + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let perms: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|o| {
                let obj = game.obj(*o);
                obj.controller == p
                    && !obj.token
                    && game.has_type(*o, CardType::Creature)
                    && !game.has_subtype(*o, "Vehicle")
            })
            .collect();
        if perms.len() <= 2 {
            to_exile.extend(perms);
            continue;
        }
        let chosen = choose_cards(game, d, p, &perms, &perms, 2, 2, &rule)?;
        to_exile.extend(chosen);
    }
    let (src, zcc) = cx.source;
    for o in to_exile {
        if game.obj(o).zone == Zone::Battlefield {
            game.move_to(o, Zone::Exile);
            if game.obj(o).zone == Zone::Exile {
                game.exiled_until_leaves.push((src, zcc, o));
                game.exiled_for_source.push((src, zcc, o));
            }
        }
    }
    Some(())
}

/// Puts a card exiled with Foreboding Steamboat into its owner's graveyard; if it does, investigates.
fn investigate_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let exiled: Vec<ObjId> = game
        .exiled_for_source
        .iter()
        .filter(|&&(s, sz, c)| s == src && sz == zcc && game.obj(c).zone == Zone::Exile)
        .map(|&(_, _, c)| c)
        .collect();
    let card = match exiled.as_slice() {
        [] => return Some(()),
        [one] => *one,
        _ => {
            let chosen = choose_cards(
                game,
                d,
                you,
                &exiled,
                &exiled,
                1,
                1,
                "card exiled with it to put into its owner's graveyard",
            )?;
            let Some(&picked) = chosen.first() else {
                return Some(());
            };
            picked
        }
    };
    game.move_to(card, Zone::Graveyard);
    cx.run(game, d, cx.effects);
    Some(())
}
