//! Vulpine Harvester: "Whenever one or more Phyrexians you control attack, return target artifact card from your
//! graveyard to the battlefield if its mana value is less than or equal to their total power."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "VulpineHarvester.VulpineHarvesterTriggeredAbility",
        r#"new AttacksWithCreaturesTriggeredAbility(Zone.BATTLEFIELD, new VulpineHarvesterEffect(), 1, new FilterControlledPermanent(SubType.PHYREXIAN, "Phyrexian you control"), false, false)"#,
        any_batch,
    ),
    Handler::effect("VulpineHarvester.VulpineHarvesterEffect", apply),
];

/// Returns the targeted artifact card from your graveyard to the battlefield if its mana value is at most the total
/// power of attacking Phyrexians you control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard || game.obj(card).owner != you || !game.has_type(card, CardType::Artifact) {
        return Some(());
    }
    let total_power: i32 = attackers(game)
        .into_iter()
        .filter(|&a| game.obj(a).controller == you && game.has_subtype(a, "Phyrexian"))
        .map(|a| game.power_toughness(a).0)
        .sum();
    if (game.obj(card).def.mana_value() as i32) <= total_power {
        put_onto_battlefield(game, d, card, you);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
