#[cfg(feature = "serde")]
extern crate serde;
use chrono::{DateTime, Local};
use enum_map::{Enum, EnumMap};
use log::warn;
use num_derive::FromPrimitive;
use num_traits::FromPrimitive;
use strum::{EnumIter, IntoEnumIterator};

use super::*;
use crate::{
    gamestate::{ServerTime, rewards::RewardType},
    response::Vals,
};

impl EventStatus {
    pub(crate) fn parse(data: &Vals<'_>, server_time: ServerTime) -> Self {
        let start = data.server_time_opt(2, server_time);
        let end = data.server_time_opt(3, server_time);
        let extra_end = data.server_time_opt(4, server_time);

        let typ = match data.i64_or(0, 0) {
            1 => {
                let raw = data.i64_or(1, 0);
                let theme = FromPrimitive::from_i64(raw).unwrap_or_else(|| {
                    if !matches!(raw, 0 | -1) {
                        warn!(
                            "There might be a new legendary dungeon theme -> \
                             {raw}"
                        );
                    }
                    LegendaryDungeonTheme::default()
                });
                SpecialEventType::LegendaryDungeon(theme)
            }
            2 => {
                data.ignore(1, "non-legendary event theme");
                SpecialEventType::Hellevator
            }
            3 => {
                data.ignore(1, "non-legendary event theme");
                SpecialEventType::DrivingDungeon
            }
            4 => {
                data.ignore(1, "non-legendary event theme");
                SpecialEventType::TravelingCircus
            }
            6 => {
                let raw = data.i64_or(1, 0);
                let theme = FromPrimitive::from_i64(raw).unwrap_or_else(|| {
                    if !matches!(raw, 0 | -1) {
                        warn!("There might be a new world boss theme -> {raw}");
                    }
                    WorldBossTheme::default()
                });
                SpecialEventType::WorldBoss(theme)
            }
            _ => {
                data.ignore(1, "unknown event theme");
                SpecialEventType::Unknown
            }
        };

        data.ignore(5..data.len(), "extra event status values");
        Self {
            typ,
            start,
            end,
            extra_end,
        }
    }
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    EnumIter,
    Hash,
    Default,
    FromPrimitive,
    Enum,
)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[allow(missing_docs)]
pub enum WorldBossTowerSegment {
    #[default]
    Top = 1,
    Middle,
    Bottom,
}

#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// Information about an upcoming or currently running special event.
///
/// Corresponds to the event banner/button above the Tavern in the official GUI.
/// Contains overall scheduling times for events like
/// [`Hellevator`](crate::gamestate::unlockables::Hellevator),
/// [`Legendary
/// Dungeon`],
pub struct WorldBossEvent {
    /// The number of catalysts available to spend on catapults, upgrades, and
    /// ammunition
    pub catalysts: u32,
    /// The number of medals earned
    pub medals: u32,
    /// The player's rank on their server
    pub rank: u32,
    /// The current tower segment / body part being attacked.
    ///
    /// Can be changed via
    /// [`Command::WorldBossChangeTarget`](crate::command::Command::WorldBossChangeTarget).
    pub current_segment: Option<WorldBossTowerSegment>,
    /// The amount of battle loot chests we have available to collect
    pub battle_reward_chests: u32,
    /// The time until the next attack
    pub attack_timer: Option<DateTime<Local>>,
    /// The next time the battle loot will be issued
    pub next_battle_loot_issued: Option<DateTime<Local>>,
    /// The amount of damage we do per hour
    pub damage_per_hour: u32,
    /// The amount of damage a single attack does
    pub damage_per_attack: u32,
    /// The damage comparative players do
    pub damage_comparative: u32,
    /// The amount of loot we get per hour
    pub loot_per_hour: u32,
    /// Information about the currently ongoing fight
    pub battle: Option<WorldBossBattle>,

    /// The projectiles available in the shop.
    /// Must have called `Command::DungeonEnter` to have this available
    pub projectile_offers: Vec<ProjectileOffer>,

    /// The catapult upgrades available in the shop.
    /// Must have called `Command::DungeonEnter` to have this available
    pub upgrade_offers: Vec<UpgradeOffer>,

    /// Information about the catapult, if active.
    ///
    /// A catapult can be rented via
    /// [`Command::WorldBossBuyCatapult`](crate::command::Command::WorldBossBuyCatapult)
    /// and destroyed via
    /// [`Command::WorldBossRemoveCatapult`](crate::command::Command::WorldBossRemoveCatapult).
    pub catapult: Option<WorldBossCatapult>,
    /// Information about currently loaded projectile ammunition, if any.
    ///
    /// Projectiles can be bought via
    /// [`Command::WorldBossProjectileBuy`](crate::command::Command::WorldBossProjectileBuy).
    pub projectile: Option<WorldBossProjectile>,

    /// The amount of ranks available on the "international" tab (#servers)
    pub max_international_ranks: Option<u32>,
    /// The amount of players available on the "damage" tab
    pub max_world_ranks: Option<u32>,
    /// Honestly not sure what this is. This seems to be a max rank, such as
    /// the others, but I can't figure out for what.
    pub max_fighter_ranks: Option<u32>,

    /// The amount of chests, that are available for automatic, daily pickup.
    /// You should pick these up before doing any interactions
    pub available_daily_chests: EnumMap<WorldBossChest, u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumIter, Hash, Enum)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// The types of daily chests available for collection in the World Boss event
pub enum WorldBossChest {
    /// Hourly battle loot chest based on damage dealt
    BattleLoot,
    /// Chest awarded for attacking the boss's designated weak point at least
    /// once
    WeakPointChest,
    /// Chest awarded to the heroes who land the killing blow on a segment (5
    /// per segment)
    KillStealChest,
    /// Chest awarded to the heroes who dealt the most total damage to a segment
    /// (3 per segment)
    DamageMasterChest,
    /// Chest awarded to the heroes who dealt the highest damage in a single hit
    /// to a segment (3 per segment)
    SingleHitChest,
}

impl WorldBossEvent {
    pub(crate) fn update(&mut self, data: &Vals<'_>, server_time: ServerTime) {
        self.catalysts = data.u32_or(0, 0);
        self.medals = data.u32_or(1, 0);
        self.rank = data.u32_or(2, 0);
        self.current_segment = data.enum_opt(3);
        data.ignore(4, "unknown world boss character field, observed 576");

        self.attack_timer = data.server_time_opt(5, server_time);
        self.damage_per_attack = data.u32_or(6, 0);
        data.ignore(
            7..9,
            "unknown world boss damage fields, observed 3470 and 2029",
        );
        self.damage_per_hour = data.u32_or(9, 0);
        self.loot_per_hour = data.u32_or(10, 0);
        self.damage_comparative = data.u32_or(11, 0);
        self.battle_reward_chests = data.u32_or(12, 0);
        data.ignore(13, "unknown world boss field, observed 0");
        self.next_battle_loot_issued = data.server_time_opt(14, server_time);
        data.ignore(15..data.len(), "extra world boss character values");
    }

    pub(crate) fn update_upgrade_store(&mut self, data: &Vals<'_>) {
        if all_numeric_zero(data) {
            data.ignore_all("empty upgrade store");
            self.upgrade_offers.clear();
            return;
        }

        let complete_len = data.len() / 7 * 7;
        self.upgrade_offers = data
            .window(0..complete_len)
            .chunks(7)
            .map(|chunk| UpgradeOffer::parse(&chunk))
            .collect();
        data.ignore(complete_len..data.len(), "partial upgrade offer");
    }

    pub(crate) fn update_ammo_store(&mut self, data: &Vals<'_>) {
        if all_numeric_zero(data) {
            data.ignore_all("empty ammo store");
            self.projectile_offers.clear();
            return;
        }

        let complete_len = data.len() / 6 * 6;
        self.projectile_offers = data
            .window(0..complete_len)
            .chunks(6)
            .map(|chunk| ProjectileOffer::parse(&chunk))
            .collect();
        data.ignore(complete_len..data.len(), "partial projectile offer");
    }

    pub(crate) fn update_daily_chests(&mut self, data: &Vals<'_>) {
        for (pos, chest) in self.available_daily_chests.values_mut().enumerate()
        {
            *chest = data.u32_or(pos, 0);
        }
        data.ignore(5..data.len(), "extra world boss daily chest values");
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, EnumIter, Hash, Default, FromPrimitive,
)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// The type of this ammunition
pub enum WorldBossProjectileType {
    // Always active
    /// Deals extra flat damage on every hit
    Impacting = 1,
    /// Only active below 30% boss health
    Biting = 2,
    /// Only active above 70% boss health
    Mangling = 3,
    #[default]
    /// An unknown or unhandled event type
    Unknown,
}

#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// Information about the player's active World Boss projectile ammunition.
///
/// Each attack consumes 1 projectile. Stacks up to 99 shots of the same type;
/// purchasing a different projectile type replaces any existing ammunition.
pub struct WorldBossProjectile {
    /// The type this ammunition is of
    pub typ: WorldBossProjectileType,
    /// The amount of this ammo, that we still have left
    pub amount: u32,
    /// The extra amount of damage this ammo does. The value here is a
    /// percentage, so 80 here would mean 80% more dmg
    pub extra_dmg: u32,
}

impl WorldBossProjectile {
    pub(crate) fn parse(data: &Vals<'_>) -> Option<Self> {
        if all_numeric_zero(data) {
            data.ignore_all("empty projectile data");
            return None;
        }
        data.ignore(3..data.len(), "extra world boss projectile values");
        Some(Self {
            typ: data.enum_opt(0).unwrap_or_default(),
            amount: data.u32_or(1, 0),
            extra_dmg: data.u32_or(2, 0),
        })
    }
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// Information about an ongoing World Boss battle
pub struct WorldBossBattle {
    /// The level/stage/number of the boss in the ongoing boss battles.
    /// Basically just the number next to "WORLD BOSS" in the official UI
    pub boss_nr: u32,
    /// Honestly, no idea what this is, it was just 40 for me. This is just
    /// public in case, this turns out to be important, but is probably going
    /// to be renamed/removed in a later version
    pub unknown: i64,
    /// The segment marked as the weak point of the world boss
    pub weak_point: Option<WorldBossTowerSegment>,
    /// Have we already hit the hitpoint for the chest?
    pub weak_point_hit: bool,
    /// The three levels of the boss, that you can fight
    pub segments: EnumMap<WorldBossTowerSegment, WorldBossTowerSegmentInfo>,
}

impl WorldBossBattle {
    pub(crate) fn parse(data: &Vals<'_>) -> Self {
        let boss_nr = data.u32_or(0, 0);
        let unknown = data.i64_or(1, 0);
        let weak_point = data.enum_opt(2);
        let weak_point_hit = data.u32_or(3, 0) == 1;
        let mut segments = EnumMap::default();

        for segment in WorldBossTowerSegment::iter() {
            let start = (segment as usize - 1) * 34 + 4;
            segments[segment] = WorldBossTowerSegmentInfo::parse(
                &data.window(start..start + 34),
            );
        }
        data.ignore(106..data.len(), "extra world boss tower values");

        Self {
            boss_nr,
            unknown,
            weak_point,
            weak_point_hit,
            segments,
        }
    }
}

#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// Information about one segment / body part of the World Boss
pub struct WorldBossTowerSegmentInfo {
    /// The amount of heroes, that are currently fighting on this level of the
    pub signed_up_heroes: u32,
    //// The amount of damage all heroes did combined (I honestly don't know )
    /// The total combined damage dealt to this segment by all heroes on the
    /// server
    pub joint_damage: u64,
    /// The maximum amount of health this segment of the boss has
    pub max_health: u64,
    /// The amount of health the this segment of the boss still has
    pub remaining_health: u64,
    /// The amount of special effects currently acive
    pub active_special_attacks: u32,
    /// the 10 heroes, that did the most damage
    pub most_damage_heroes: Vec<WorldBossTowerHeroDamageSummary>,
    /// the 3 heroes, that did the most special attacks
    pub most_special_atk_heroes: Vec<WorldBossTowerHeroSpecialSummary>,
}

impl WorldBossTowerSegmentInfo {
    pub(crate) fn parse(data: &Vals<'_>) -> Self {
        let signed_up_heroes = data.u32_or(0, 0);
        let joint_damage = data.u64_or(1, 0);
        let max_health = data.u64_or(2, 0);
        let remaining_health = data.u64_or(3, 0);
        let active_special_attacks = data.u32_or(4, 0);

        let mut most_damage_heroes = Vec::with_capacity(10);
        for j in 0..10 {
            let base = 5 + j * 2;
            most_damage_heroes.push(WorldBossTowerHeroDamageSummary {
                level: data.u16_or(base, 0),
                name: data.str_or(base + 1, "").into(),
            });
        }

        let mut most_special_atk_heroes = Vec::with_capacity(3);
        for j in 0..3 {
            let base = 25 + j * 3;
            most_special_atk_heroes.push(WorldBossTowerHeroSpecialSummary {
                level: data.u16_or(base, 0),
                name: data.str_or(base + 1, "").into(),
                count: data.i64_or(base + 2, 0),
            });
        }

        Self {
            signed_up_heroes,
            joint_damage,
            max_health,
            remaining_health,
            active_special_attacks,
            most_damage_heroes,
            most_special_atk_heroes,
        }
    }
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// Summary of damage dealt by a top hero on a World Boss segment
pub struct WorldBossTowerHeroDamageSummary {
    /// The name of the hero
    pub name: Box<str>,
    /// The level this hero has
    pub level: u16,
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// Summary of special attacks performed by a top hero on a World Boss segment
pub struct WorldBossTowerHeroSpecialSummary {
    /// The name of the hero
    pub name: Box<str>,
    /// The level this hero has
    pub level: u16,
    /// Probably the amount of special attacks this hero has done. This is not
    /// displayed in the official UI, so I am just guessing here
    pub count: i64,
}

#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// Information about the player's World Boss catapult.
///
/// Can be rented via
/// [`Command::WorldBossBuyCatapult`](crate::command::Command::WorldBossBuyCatapult)
/// and destroyed via
/// [`Command::WorldBossRemoveCatapult`](crate::command::Command::WorldBossRemoveCatapult).
pub struct WorldBossCatapult {
    /// The time at which this catapult is going to break
    pub breaks: DateTime<Local>,
    /// The upgrades that have been bought to upgrade the effectiveness of this
    /// catapult
    pub upgrades: [Option<WorldBossCatapultUpgrade>; 4],
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// An upgrade applied to the World Boss catapult
pub struct WorldBossCatapultUpgrade {
    /// The type of upgrade
    pub typ: WorldBossCatapultUpgradeType,
    /// The amount of upgrades we have of this type (0..=10)
    pub amount: u8,
    /// Is only working on this specific level of the tower
    pub restriction: Option<WorldBossTowerSegment>,
    /// The effect this upgrade has. Divide this here by 100.0 to get the
    /// percentage. So 700 here would be a 7% improvement, for whatever the
    /// upgrade type is
    pub effect_val: i64,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, EnumIter, Hash, Default, FromPrimitive,
)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// The type of upgrade
pub enum WorldBossCatapultUpgradeType {
    /// Damage bonus. (Must have restriction)
    Motor = 1,
    /// Shot Speed
    Thread = 2,
    /// Extra crit hit chance
    AimingDevice = 3,
    /// Extra crit damage
    Bowl = 4,
    /// New/Unknown upgrade type
    #[default]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumIter, Hash, Enum)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// Quantity tier when buying projectiles in the world boss shop
pub enum ProjectileOfferQuantity {
    /// Small quantity package
    Small = 1,
    /// Large quantity package
    Large,
}

impl WorldBossCatapult {
    pub(crate) fn parse(
        data: &Vals<'_>,
        server_time: ServerTime,
    ) -> Option<Self> {
        let Some(breaks) = data.server_time_opt(0, server_time) else {
            data.ignore(1..data.len(), "catapult upgrades when inactive");
            return None;
        };

        let mut upgrades: [Option<WorldBossCatapultUpgrade>; 4] =
            Default::default();
        let upgrade_data = data.window(1..17);
        let complete_len = upgrade_data.len() / 4 * 4;
        for (chunk, upgrade) in upgrade_data
            .window(0..complete_len)
            .chunks(4)
            .zip(&mut upgrades)
        {
            if all_numeric_zero(&chunk) {
                chunk.ignore_all("empty catapult upgrade");
                continue;
            }
            *upgrade = Some(WorldBossCatapultUpgrade {
                typ: chunk.enum_opt(0).unwrap_or_default(),
                restriction: chunk.enum_opt(1),
                amount: chunk.u8_or(2, 0),
                effect_val: chunk.i64_or(3, 0),
            });
        }
        upgrade_data.ignore(
            complete_len..upgrade_data.len(),
            "partial catapult upgrade",
        );
        data.ignore(17..data.len(), "extra world boss catapult values");

        Some(Self { breaks, upgrades })
    }
}

#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// A quantified purchase option for projectiles
pub struct ProjectileOfferQuantified {
    /// The number of projectiles included
    pub amount: u32,
    /// The price in the appropriate currency
    pub price: u32,
}

#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// An offer to buy projectiles in the World Boss shop.
///
/// Can be purchased via
/// [`Command::WorldBossProjectileBuy`](crate::command::Command::WorldBossProjectileBuy).
pub struct ProjectileOffer {
    /// The type of projectile you are buying
    pub typ: WorldBossProjectileType,

    /// The available quantity purchase options
    pub buy_options:
        EnumMap<ProjectileOfferQuantity, ProjectileOfferQuantified>,

    /// The raw effect of this projectile
    pub effect_val: i64,
}

impl ProjectileOffer {
    pub(crate) fn parse(data: &Vals<'_>) -> Self {
        let mut buy_options = EnumMap::default();
        buy_options[ProjectileOfferQuantity::Small] =
            ProjectileOfferQuantified {
                amount: data.u32_or(1, 20),
                price: data.u32_or(4, 100),
            };
        buy_options[ProjectileOfferQuantity::Large] =
            ProjectileOfferQuantified {
                amount: data.u32_or(2, 50),
                price: data.u32_or(5, 250),
            };
        Self {
            typ: data.enum_opt(0).unwrap_or_default(),
            buy_options,
            effect_val: data.i64_or(3, 0),
        }
    }
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// An offer to upgrade the catapult in the World Boss shop.
///
/// Can be purchased via
/// [`Command::WorldBossBuyUpgrade`](crate::command::Command::WorldBossBuyUpgrade).
pub struct UpgradeOffer {
    /// The type of upgrade, that we are offered to buy
    pub typ: WorldBossCatapultUpgradeType,
    /// The restiction in terms of which segment this upgrade works on, if any
    pub restriction: Option<WorldBossTowerSegment>,
    /// The effect this item has
    pub effect_value: i64,
    /// The price of the upgrade, which is payed by `main_price_type` as a
    /// currency. This price is scaled down based on how much of the catapult
    /// you still have left, so if you only have 1 out of the 10 hours
    /// left, you only pay 10% of this
    pub raw_main_price: u64,
    /// The resource you have to use to buy this upgrade
    pub main_price_type: RewardType,
    /// The amount of catalysts you have to pay to buy this offer together with
    /// the main payment type. This price is scaled down based on how much of
    /// the catapult you still have left, so if you only have 1 out of the
    /// 10 hours left, you only pay 10% of this
    pub raw_catalyst_price: u64,
    /// The amount of mushrooms this upgrade would cost, if you were to pay
    /// with mushrooms. This price is scaled down based on how much of the
    /// catapult you still have left, so if you only have 1 out of the 10 hours
    /// left, you only pay 10% of this
    pub raw_mushroom_price: u64,
}

impl UpgradeOffer {
    pub(crate) fn parse(data: &Vals<'_>) -> Self {
        Self {
            typ: data.enum_opt(0).unwrap_or_default(),
            restriction: data.enum_opt(1),
            effect_value: data.i64_or(2, 0),
            raw_main_price: data.u64_or(3, u64::MAX),
            main_price_type: RewardType::parse(data.i64_or(4, 0)),
            raw_catalyst_price: data.u64_or(5, u64::MAX),
            raw_mushroom_price: data.u64_or(6, u64::MAX),
        }
    }
}
