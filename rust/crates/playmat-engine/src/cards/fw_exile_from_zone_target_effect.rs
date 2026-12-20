//! `ExileFromZoneTargetEffect(zone, withSource)`: "target player exiles a card from their [hand/graveyard]"
//! (handles the 2-arg overloads such as Parallax Nexus's `Zone.HAND, true`; `transpile.py` already handles the
//! `Zone.HAND, ..., false` and `Zone.GRAVEYARD, ..., bool` forms directly).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ExileFromZoneTargetEffect", apply)
    .args(&["one_of:Zone.HAND|Zone.GRAVEYARD", "bool"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else { return Some(()) };
    let zone = cx.args.first()?.as_str();
    let with_source = cx.args.get(1).is_some_and(|s| s == "true");
    let cards: Vec<ObjId> = match zone {
        "Zone.HAND" => game.player(p).hand.clone(),
        "Zone.GRAVEYARD" => game.player(p).graveyard.clone(),
        _ => return Some(()),
    };
    if cards.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, p, &cards, &cards, 1, 1, "exile")?;
    for c in chosen {
        game.move_to(c, Zone::Exile);
        if with_source && game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).exiled_with = Some(cx.source);
            game.exiled_for_source.push((cx.source.0, cx.source.1, c));
        }
    }
    Some(())
}
