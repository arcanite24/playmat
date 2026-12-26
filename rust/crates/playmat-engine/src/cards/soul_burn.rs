//! Soul Burn: "{X}{2}{B}. Spend only black and/or red mana on X.
//! Soul Burn deals X damage to any target. You gain life equal to the damage dealt, but not more than the amount of
//! {B} spent on X, the player's life total before the damage was dealt, the planeswalker's loyalty before the damage
//! was dealt, or the creature's toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SoulBurn.SoulBurnEffect", apply)];

/// Deals X damage to any target and gains life capped by the black mana spent on X and the target's toughness,
/// loyalty, or life total before damage is dealt.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = cx.item.x;
    if x <= 0 {
        return Some(());
    }
    let Some(target) = cx.target(0) else {
        return Some(());
    };
    let src = cx.source_id();
    let src_obj = game.obj(src);
    let total_paid = src_obj.mana_spent as i32;
    let total_black = src_obj.spent_colors[Color::B.index()] as i32;
    let black_on_colored = (src_obj.def.printed().colored[Color::B.index()] as i32).min(total_black);
    let black_remaining = (total_black - black_on_colored).max(0);
    let non_black_remaining = (total_paid - total_black).max(0);
    let non_x_generic_paid = (total_paid - black_on_colored - x).max(0);
    let black_required_for_non_x = (non_x_generic_paid - non_black_remaining).max(0);
    let mut life_to_gain = x.min((black_remaining - black_required_for_non_x).max(0));

    match target {
        Target::Obj(id) => {
            if game.obj(id).zone != Zone::Battlefield {
                return Some(());
            }
            if game.has_type(id, CardType::Creature) {
                life_to_gain = life_to_gain.min(game.power_toughness(id).1);
            } else if game.has_type(id, CardType::Planeswalker) {
                life_to_gain = life_to_gain.min(game.obj(id).counter("loyalty"));
            } else {
                return Some(());
            }
            deal_damage(game, src, Target::Obj(id), x, false);
        }
        Target::Player(p) => {
            if game.player(p).lost {
                return Some(());
            }
            life_to_gain = life_to_gain.min(game.player(p).life);
            deal_damage(game, src, Target::Player(p), x, false);
        }
    }
    if life_to_gain > 0 {
        gain_life(game, cx.controller(), life_to_gain);
    }
    Some(())
}
