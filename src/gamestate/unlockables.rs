use std::num::NonZeroU8;

use chrono::{DateTime, Local};
use enum_map::Enum;
use log::{error, warn};
use num_derive::FromPrimitive;
use num_traits::FromPrimitive;
use strum::EnumIter;

use super::*;
use crate::{PlayerId, gamestate::items::*};

/// Information about the Hellevator event on the server. If it is active, you
/// can get more detailed info via `active()`
#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HellevatorEvent {
    /// The time the hellevator event was enabled at
    pub start: Option<DateTime<Local>>,
    /// The time the hellevator event will be disabled at
    pub end: Option<DateTime<Local>>,
    /// The time at which you will no longer be able to collect things for the
    /// hellevator
    pub collect_time_end: Option<DateTime<Local>>,
    /// Contains the hellevator. This can be some(x), even if the event is not
    /// going, so you should use the `active()` functions to get this
    pub(crate) active: Option<Hellevator>,
}

#[derive(Debug)]
/// The status of the Hellevator event.
pub enum HellevatorStatus<'a> {
    /// The event is ongoing, but you have to send a `HellevatorEnter` command
    /// to start using it
    NotEntered,
    /// The event is currently not available
    NotAvailable,
    /// The event has ended, but you can still claim the final reward
    RewardClaimable,
    /// A reference to the
    Active(&'a Hellevator),
}

impl HellevatorEvent {
    pub(crate) fn update_time(
        &mut self,
        data: &Vals<'_>,
        server_time: ServerTime,
    ) {
        self.start = data.server_time_opt(0, server_time);
        self.end = data.server_time_opt(1, server_time);
        data.ignore(2, "unknown event time value");
        self.collect_time_end = data.server_time_opt(3, server_time);
        data.ignore(4..data.len(), "extra event time values");
    }

    /// Checks if the event has started and not yet ended compared to the
    /// current time
    #[must_use]
    pub fn is_event_ongoing(&self) -> bool {
        let now = Local::now();
        matches!((self.start, self.end), (Some(start), Some(end)) if end > now && start < now)
    }

    /// If the Hellevator event is active, this returns a reference to the
    /// Information about it. Note that you still need to check the level >= 10
    /// requirement yourself
    #[must_use]
    pub fn status(&self) -> HellevatorStatus<'_> {
        match self.active.as_ref() {
            None => HellevatorStatus::NotAvailable,
            Some(h) if !self.is_event_ongoing() => {
                if let Some(cend) = self.collect_time_end
                    && !h.has_final_reward
                    && Local::now() < cend
                {
                    return HellevatorStatus::RewardClaimable;
                }
                HellevatorStatus::NotAvailable
            }
            Some(h) if h.current_floor == 0 => HellevatorStatus::NotEntered,
            Some(h) => HellevatorStatus::Active(h),
        }
    }
}

#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// Information about the player's current Hellevator run and guild raid state.
pub struct Hellevator {
    /// The number of key cards currently available. One card generates every
    /// 30 minutes up to a cap of 15.
    pub key_cards: u32,
    /// The current floor the player is on.
    pub current_floor: u32,
    /// The total points (Hell Tokens) earned in the current Hellevator run.
    pub points: u32,
    /// Whether the final reward chest has been claimed via
    /// [`Command::HellevatorClaimFinal`].
    pub has_final_reward: bool,

    /// Guild points (Hell Tokens) earned today.
    pub guild_points_today: u32,
    /// The current rank of the player's guild. See
    /// [`Command::HellevatorViewGuildRanking`]
    /// to refresh or view it.
    pub guild_rank: u32,
    /// Information about each plain (group of 50 floors) in the guild raid.
    /// Attack a plain with
    /// [`Command::HellevatorJoinHellAttack`].
    pub guild_raid_floors: Vec<HellevatorRaidFloor>,

    /// The time at which signups for the guild raid begin.
    pub guild_raid_signup_start: DateTime<Local>,
    /// The time at which the guild raid battle begins.
    pub guild_raid_start: DateTime<Local>,
    /// Rewards obtained from defeating monsters in the Hellevator.
    pub monster_rewards: Vec<HellevatorMonsterReward>,

    /// The highest floor the player has reached.
    pub own_best_floor: u32,
    /// The three treats currently available in the Hellevator shop. Purchase
    /// with
    /// [`Command::HellevatorBuy`] or
    /// reroll
    /// with [`Command::HellevatorRefreshShop`].
    pub shop_items: [HellevatorShopTreat; 3],

    /// The treat currently active and granting a buff, if any.
    pub current_treat: Option<HellevatorShopTreat>,

    /// The time when the next free key card will be generated (every 30
    /// minutes up to the 15-card cap).
    pub next_card_generated: Option<DateTime<Local>>,
    /// The time of the next daily reset for the Hellevator (resets current
    /// floor downwards by 20 at midnight server time).
    pub next_reset: Option<DateTime<Local>>,
    /// The date when the player started contributing to the guild in this
    /// event.
    pub start_contrib_date: Option<DateTime<Local>>,

    /// Daily rewards earned yesterday. Claim with
    /// [`Command::HellevatorClaimDailyYesterday`].
    pub rewards_yesterday: Option<HellevatorDailyReward>,
    /// Daily rewards available today. Claim with
    /// [`Command::HellevatorClaimDaily`].
    pub rewards_today: Option<HellevatorDailyReward>,
    /// Daily rewards projected for the next day.
    pub rewards_next: Option<HellevatorDailyReward>,

    /// The active daily treat bonus buff (e.g. extra weapon damage added from
    /// day 2 onwards), if any.
    pub daily_treat_bonus: Option<HellevatorTreatBonus>,

    /// The monster currently encountered on this floor, if any. Fight with
    /// [`Command::HellevatorFight`].
    pub current_monster: Option<HellevatorMonster>,

    /// Hellevator points (Hell Tokens) earned today.
    pub earned_today: u32,
    /// Hellevator points (Hell Tokens) earned yesterday.
    pub earned_yesterday: u32,

    pub(crate) brackets: Vec<u32>,
}

#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// A daily treat bonus active during the Hellevator event.
pub struct HellevatorTreatBonus {
    /// The position at which the item is worn
    pub typ: HellevatorTreatBonusType,
    /// The strength or amount of the bonus.
    pub amount: u32,
}

#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// A monster encountered on a Hellevator floor.
pub struct HellevatorMonster {
    /// All the monsters, that the player has seen already. I have only checked
    pub id: i64,
    /// The level of this pet, or 0 if not yet unlocked.
    pub level: u32,
    /// The position at which the item is worn
    pub typ: HellevatorMonsterElement,
}

#[derive(Debug, Clone, Default, Copy, PartialEq, Eq, Hash, FromPrimitive)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// Elemental damage type of a Hellevator monster.
pub enum HellevatorMonsterElement {
    /// Fire element (Luck).
    Fire = 1,
    /// Cold element.
    Cold = 2,
    /// Lightning element.
    Lightning = 3,
    #[default]
    /// Unknown or unclassified element.
    Unknown = 240,
}

impl HellevatorMonster {
    pub(crate) fn parse(data: &Vals<'_>) -> Option<Self> {
        let Ok(id) = data.i64(0) else {
            data.ignore_all("empty or malformed monster id");
            return None;
        };

        let level = data.u32_or(1, 0);
        let typ = data.enum_opt(2).unwrap_or_default();
        data.ignore(3..data.len(), "extra monster values");
        Some(Self { id, level, typ })
    }
}

impl HellevatorTreatBonus {
    pub(crate) fn parse(data: &Vals<'_>) -> Option<Self> {
        if data.len() < 2 {
            data.ignore_all("incomplete hellevator treat bonus");
            return None;
        }

        let typ = data.enum_opt(0).unwrap_or_default();
        let amount = data.u32_or(1, 0);
        data.ignore(2..data.len(), "extra treat bonus values");
        Some(Self { typ, amount })
    }
}

#[derive(Debug, Clone, Default, Copy, PartialEq, Eq, Hash, FromPrimitive)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// The type of Hellevator daily treat bonus.
pub enum HellevatorTreatBonusType {
    /// Bonus percentage damage against monsters.
    ExtraDamage = 14,
    #[default]
    /// An unknown bonus type.
    Unknown = 240,
}

#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// A reward granted for defeating a Hellevator monster.
pub struct HellevatorMonsterReward {
    /// The position at which the item is worn
    pub typ: HellevatorMonsterRewardTyp,
    /// The amount of the reward.
    pub amount: u64,
}

#[derive(Debug, Clone, Default, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// The category of reward dropped by a Hellevator monster.
pub enum HellevatorMonsterRewardTyp {
    /// Hellevator event points (Hell Tokens).
    Points,
    /// Beer / thirst tickets.
    Tickets,
    /// Premium currency (mushrooms).
    Mushrooms,
    /// Gold/silver currency.
    Silver,
    /// Lucky coins for the wheel of fortune.
    LuckyCoin,
    /// Fortress wood resource.
    Wood,
    /// Fortress stone resource.
    Stone,
    /// Blacksmith arcane splinters resource.
    Arcane,
    /// Blacksmith metal resource.
    Metal,
    /// Underworld souls resource.
    Souls,
    /// Pet food fruit of a specific habitat.
    Fruit(HabitatType),

    #[default]
    /// An unknown reward type.
    Unknown,
}

impl HellevatorMonsterRewardTyp {
    pub(crate) fn parse(data: i64) -> HellevatorMonsterRewardTyp {
        match data {
            1 => HellevatorMonsterRewardTyp::Points,
            2 => HellevatorMonsterRewardTyp::Tickets,
            3 => HellevatorMonsterRewardTyp::Mushrooms,
            4 => HellevatorMonsterRewardTyp::Silver,
            5 => HellevatorMonsterRewardTyp::LuckyCoin,
            6 => HellevatorMonsterRewardTyp::Wood,
            7 => HellevatorMonsterRewardTyp::Stone,
            8 => HellevatorMonsterRewardTyp::Arcane,
            9 => HellevatorMonsterRewardTyp::Metal,
            10 => HellevatorMonsterRewardTyp::Souls,
            11 => HellevatorMonsterRewardTyp::Fruit(HabitatType::Shadow),
            12 => HellevatorMonsterRewardTyp::Fruit(HabitatType::Light),
            13 => HellevatorMonsterRewardTyp::Fruit(HabitatType::Earth),
            14 => HellevatorMonsterRewardTyp::Fruit(HabitatType::Fire),
            15 => HellevatorMonsterRewardTyp::Fruit(HabitatType::Water),

            _ => HellevatorMonsterRewardTyp::Unknown,
        }
    }
}

#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// State of a plain (50-floor section) in the Hellevator guild raid.
pub struct HellevatorRaidFloor {
    pub(crate) today: i64,
    pub(crate) yesterday: i64,

    /// The Hellevator points (Hell Tokens) rewarded for clearing this plain.
    pub point_reward: u32,
    /// The silver rewarded for clearing this plain.
    pub silver_reward: u64,

    /// Names of guild members assigned to this plain today.
    pub today_assigned: Vec<String>,
    /// Names of guild members assigned to this plain yesterday.
    pub yesterday_assigned: Vec<String>,
}

#[derive(Debug, Clone, Default, Copy, PartialEq, Eq, Hash, FromPrimitive)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// The kinds of treats available in the Hellevator shop.
pub enum HellevatorTreatType {
    /// Chocolate chilli pepper treat.
    ChocolateChilliPepper = 1,
    /// Peppermint chocolate treat.
    PeppermintChocolate = 2,
    /// Electroshock treat.
    Electroshock = 3,
    /// Chill ice cream treat.
    ChillIceCream = 4,
    /// Crackling chewing gum treat.
    CracklingChewingGum = 5,
    /// Peppermint chewing gum treat.
    PeppermintChewingGum = 6,
    /// Beer biscuit treat.
    BeerBiscuit = 7,
    /// Ginger bread heart treat.
    GingerBreadHeart = 8,
    /// Fortune cookie treat.
    FortuneCookie = 9,
    /// Canned spinach treat.
    CannedSpinach = 10,
    /// Stone biscuit treat.
    StoneBiscuit = 11,
    /// Organic granola bar treat.
    OrganicGranolaBar = 12,
    /// Chocolate gold coin treat.
    ChocolateGoldCoin = 13,
    #[default]
    /// An unknown treat type.
    Unknown = 230,
}

#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// A treat available for purchase in the Hellevator shop or currently active.
///
/// Can be purchased via
/// [`Command::HellevatorBuy`].
pub struct HellevatorShopTreat {
    /// Whether this treat is a special / premium offer.
    pub is_special: bool,
    /// The position at which the item is worn
    pub typ: HellevatorTreatType,
    /// Price in key cards or mushrooms.
    pub price: u32,
    /// Duration of the effect in floors (stacks up to 24 floors).
    pub duration: u32,
    /// The strength or magnitude of the treat's effect.
    pub effect_strength: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// Daily rewards available from the Hellevator based on guild performance.
pub struct HellevatorDailyReward {
    // TODO: What is the purpose of these fields?
    pub(crate) start_level: u16,
    pub(crate) end_level: u16,

    /// Number of gold chests rewarded.
    pub gold_chests: u16,
    /// Amount of silver rewarded.
    pub silver: u64,

    /// Number of fortress chests rewarded.
    pub fortress_chests: u16,
    /// Amount of wood rewarded.
    pub wood: u64,
    /// Amount of stone rewarded.
    pub stone: u64,

    /// Number of blacksmith chests rewarded.
    pub blacksmith_chests: u16,
    /// The amount of arcane splinters resource currently stored.
    pub arcane: u64,
    /// The amount of metal resource currently stored.
    pub metal: u64,
}

impl HellevatorDailyReward {
    /// Returns `true` if the daily reward can be claimed
    #[must_use]
    pub fn claimable(&self) -> bool {
        self.gold_chests > 0
            || self.fortress_chests > 0
            || self.blacksmith_chests > 0
    }

    pub(crate) fn parse(data: &Vals<'_>) -> Option<HellevatorDailyReward> {
        if data.len() < 10 {
            data.ignore_all("incomplete hellevator daily reward");
            return None;
        }

        let reward = HellevatorDailyReward {
            start_level: data.u16_or(0, 0),
            end_level: data.u16_or(1, 0),
            gold_chests: data.u16_or(2, 0),
            silver: data.u64_or(5, 0),
            fortress_chests: data.u16_or(3, 0),
            wood: data.u64_or(6, 0),
            stone: data.u64_or(7, 0),
            blacksmith_chests: data.u16_or(4, 0),
            arcane: data.u64_or(8, 0),
            metal: data.u64_or(9, 0),
        };
        data.ignore(10..data.len(), "extra daily reward values");
        Some(reward)
    }
}

impl Hellevator {
    /// Converts the rank of a guild in the Hellevator into the reward bracket,
    /// that they would be in (1 to 25). If the rank would gain no rewards, none
    /// is returned here
    #[must_use]
    pub fn rank_to_rewards_rank(&self, rank: u32) -> Option<u32> {
        let mut rank_limit = 0;
        let mut bracket = 0;
        for bracket_len in &self.brackets {
            bracket += 1;
            rank_limit += *bracket_len;
            if rank <= rank_limit {
                return Some(bracket);
            }
        }
        None
    }

    pub(crate) fn update(&mut self, data: &Vals<'_>, server_time: ServerTime) {
        self.key_cards = data.u32_or(0, 0);
        self.next_card_generated = data.server_time_opt(1, server_time);
        self.next_reset = data.server_time_opt(2, server_time);
        self.current_floor = data.u32_or(3, 0);
        self.points = data.u32_or(4, 0);
        self.start_contrib_date = data.server_time_opt(5, server_time);
        self.has_final_reward = data.i64_or(6, 0) == 1;
        self.own_best_floor = data.u32_or(7, 0);

        for (pos, shop_item) in self.shop_items.iter_mut().enumerate() {
            shop_item.typ = data.enum_opt(8 + pos).unwrap_or_default();
            shop_item.is_special = data.i64_or(11 + pos, 0) > 0;
            shop_item.price = data.u32_or(14 + pos, u32::MAX);
            shop_item.duration = data.u32_or(17 + pos, 0);
            shop_item.effect_strength = data.u32_or(20 + pos, 0);
        }

        let current_typ = data.i64_or(23, 0);
        self.current_treat = if current_typ > 0 {
            Some(HellevatorShopTreat {
                typ: FromPrimitive::from_i64(current_typ).unwrap_or_default(),
                is_special: data.i64_or(24, 0) > 0,
                price: 0,
                duration: data.u32_or(25, 0),
                effect_strength: data.u32_or(26, 0),
            })
        } else {
            data.ignore(24..27, "unused current treat values");
            None
        };

        self.earned_today = data.u32_or(27, 0);
        data.ignore(28, "rank fall acknowledgement");
        self.earned_yesterday = data.u32_or(29, 0);
        data.ignore(30..32, "unmodelled earned reward fields");
        data.ignore(32..data.len(), "extra hellevator save values");
    }

    pub(crate) fn update_raid_participants(
        &mut self,
        data: &Vals<'_>,
        target: fn(&mut HellevatorRaidFloor) -> &mut Vec<String>,
    ) {
        for floor in &mut self.guild_raid_floors {
            target(floor).clear();
        }

        let pair_count = data.len() / 2;
        for pair in data.window(0..pair_count * 2).chunks(2) {
            let name = pair.get_str(0).unwrap_or_default();
            let floor = pair.usize(1).ok().unwrap_or_default();
            if floor == 0 {
                continue;
            }
            if self.guild_raid_floors.len() < floor {
                self.guild_raid_floors.resize_with(floor, Default::default);
            }
            if let Some(raid_floor) = self.guild_raid_floors.get_mut(floor - 1)
            {
                target(raid_floor).push(name.to_owned());
            }
        }
        data.ignore(
            pair_count * 2..data.len(),
            "odd trailing participant value",
        );
    }

    pub(crate) fn update_raid_fights(
        &mut self,
        data: &Vals<'_>,
        server_time: ServerTime,
    ) {
        self.guild_raid_signup_start =
            data.server_time_opt(0, server_time).unwrap_or_default();
        self.guild_raid_start =
            data.server_time_opt(1, server_time).unwrap_or_default();

        let tail = data.window(2..data.len());
        let floor_count = tail.len() / 5;
        if self.guild_raid_floors.len() < floor_count {
            self.guild_raid_floors
                .resize_with(floor_count, Default::default);
        }
        for (chunk, floor) in tail
            .window(0..floor_count * 5)
            .chunks(5)
            .zip(&mut self.guild_raid_floors)
        {
            chunk.ignore(0, "unknown raid floor value");
            floor.today = chunk.i64_or(1, 0);
            floor.yesterday = chunk.i64_or(2, 0);
            floor.point_reward = chunk.u32_or(3, 0);
            floor.silver_reward = chunk.u64_or(4, 0);
        }
        for floor in self.guild_raid_floors.iter_mut().skip(floor_count) {
            floor.today = 0;
            floor.yesterday = 0;
            floor.point_reward = 0;
            floor.silver_reward = 0;
        }
        tail.ignore(floor_count * 5..tail.len(), "partial raid fight values");
    }

    pub(crate) fn update_monster_rewards(&mut self, data: &Vals<'_>) {
        self.monster_rewards.clear();

        let reward_count = data.len() / 3;
        for chunk in data.window(0..reward_count * 3).chunks(3) {
            let raw_typ = chunk.i64_or(0, 0);
            if raw_typ <= 0 {
                chunk.ignore(1..3, "empty monster reward values");
                continue;
            }
            let flag = chunk.i64_or(1, 0);
            if flag != 0 {
                warn!("hellevator monster t: {flag}");
            }
            let typ = HellevatorMonsterRewardTyp::parse(raw_typ);
            let amount = chunk.u64_or(2, 0);
            self.monster_rewards
                .push(HellevatorMonsterReward { typ, amount });
        }
        data.ignore(
            reward_count * 3..data.len(),
            "partial monster reward values",
        );
    }

    pub(crate) fn update_brackets(&mut self, data: &Vals<'_>) {
        let mut parsed = Vec::with_capacity(data.len());
        let mut valid = true;
        for raw in data.iter() {
            match raw.parse::<u32>() {
                Ok(value) => parsed.push(value),
                Err(_) => valid = false,
            }
        }
        self.brackets = if valid { parsed } else { Vec::new() };
    }
}

#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// Information about the witch cauldron and unlocked enchantments.
pub struct Witch {
    /// The item type the witch wants today
    pub required_item: Option<EquipmentSlot>,
    /// Whether or not the cauldron is bubbling
    pub cauldron_bubbling: bool,
    /// The enchant role collection progress from 0-100
    pub progress: u32,
    /// The price in silver to enchant an item
    pub enchantment_price: u64,
    /// Contains the ident to use when you want to apply the enchantment. If
    /// this is `None`, the enchantment has not been unlocked yet
    pub enchantments: EnumMap<Enchantment, Option<EnchantmentIdent>>,
}

/// The S&F server needs a character specific value for enchanting items. This
/// is that value
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct EnchantmentIdent(pub(crate) NonZeroU8);

impl Witch {
    pub(crate) fn update(&mut self, data: &Vals<'_>) -> Result<(), SFError> {
        data.ignore(0..2, "unknown witch values");
        self.enchantment_price = data.u64_or(35, u64::MAX);
        self.required_item = None;
        if data.i64(33)? == 0 {
            let raw_required = data.i64(34)?;
            for slot in EquipmentSlot::iter() {
                let id = i64::from(slot.raw_id());
                if id == raw_required {
                    self.required_item = Some(slot);
                    break;
                }
            }
        } else {
            data.ignore(34, "no required item when needs more is set");
        }
        if self.required_item.is_none() {
            self.cauldron_bubbling = true;
            data.ignore(2..4, "unused witch progress values");
        } else {
            // I would like to offer the raw values here, but the -1 just
            // makes this annoying. A Option<(u32, u32)> is also weird
            let raw_current = data.i64(2)?;
            let current: i32 = raw_current.try_into().map_err(|_| {
                SFError::ParsingError(format!(
                    "{}: {}",
                    "witch current", raw_current
                ))
            })?;
            let raw_target = data.i64(3)?;
            let target: i32 = raw_target.try_into().map_err(|_| {
                SFError::ParsingError(format!(
                    "{}: {}",
                    "witch target", raw_target
                ))
            })?;
            #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
            if current < 0 || target <= 0 {
                self.progress = 100;
            } else {
                let current = f64::from(current);
                let target = f64::from(target);
                // Deliberately unclamped, matching the runtime behaviour.
                self.progress = ((current / target) * 100.0) as u32;
            }
        }

        let raw_count = data.i64(4)?;
        let e_count: u8 = raw_count.try_into().map_err(|_| {
            SFError::ParsingError(format!("{}: {}", "enchant count", raw_count))
        })?;
        for i in 0..e_count {
            let pos = 6 + 3 * usize::from(i);
            data.ignore(pos - 1, "unused witch enchant value");
            let iid = data.i64(pos)? - 1;
            data.ignore(pos + 1, "unused witch enchant value");
            let key = match iid {
                0 => continue,
                10 => Enchantment::SwordOfVengeance,
                30 => Enchantment::MariosBeard,
                40 => Enchantment::ManyFeetBoots,
                50 => Enchantment::ShadowOfTheCowboy,
                60 => Enchantment::AdventurersArchaeologicalAura,
                70 => Enchantment::ThirstyWanderer,
                80 => Enchantment::UnholyAcquisitiveness,
                90 => Enchantment::TheGraveRobbersPrayer,
                100 => Enchantment::RobberBaronRitual,
                x => {
                    warn!("Unknown witch enchant itemtype: {x}");
                    continue;
                }
            };
            if let Some(val) = NonZeroU8::new(i + 1) {
                *self.enchantments.get_mut(key) = Some(EnchantmentIdent(val));
            }
        }
        data.ignore(
            5 + 3 * usize::from(e_count)..32,
            "unused witch enchant slots",
        );
        data.ignore(32, "unused witch value");
        data.ignore(36..data.len(), "extra witch values");
        Ok(())
    }
}

#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// Information about the blacksmith resources and daily dismantling limit.
pub struct Blacksmith {
    /// The amount of metal resource currently stored.
    pub metal: u64,
    /// The amount of arcane splinters resource currently stored.
    pub arcane: u64,
    /// The number of item dismantles remaining today.
    pub dismantle_left: u8,
    /// This seems to keep track of when you last dismantled. No idea why
    pub last_dismantled: Option<DateTime<Local>>,
}

impl Blacksmith {
    pub(crate) fn update(
        &mut self,
        data: &Vals<'_>,
        server_time: ServerTime,
    ) -> Result<(), SFError> {
        self.dismantle_left = data.u8_or(0, 0);
        let raw_time = data.i64(1)?;
        self.last_dismantled =
            server_time.convert_to_local(raw_time, "bs time");
        data.ignore(2..data.len(), "extra blacksmith values");
        Ok(())
    }
}

const PETS_PER_HABITAT: usize = 20;

#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// Information about the player's pet collection and habitats.
pub struct Pets {
    /// The total amount of pets collected in all habitats
    pub total_collected: u16,
    /// The rank this pet collection achieved in the hall of fame
    pub rank: u32,
    /// The honor this pet collection has gained
    pub honor: u32,
    /// The maximum level any pet can currently reach.
    pub max_pet_level: u16,
    /// Information about the pvp opponent you can attack with your pets
    pub opponent: PetOpponent,
    /// Information about all the different habitats
    pub habitats: EnumMap<HabitatType, Habitat>,
    /// The next time the exploration will be possible without spending a
    /// mushroom
    pub next_free_exploration: Option<DateTime<Local>>,
    /// The bonus the player receives from pets
    pub atr_bonus: EnumMap<AttributeType, u32>,
}

/// Maps the index of the pet in their habitat to their base stats
#[cfg(feature = "simulation")]
static PET_BASE_STAT_ARRAY: [u32; 20] = [
    10, 11, 12, 13, 14, 16, 18, 20, 25, 30, 35, 40, 50, 60, 70, 80, 100, 130,
    160, 160,
];

/// Maps the habitat relativ eindex of the pet to their class
#[cfg(feature = "simulation")]
#[rustfmt::skip]
static PET_CLASS_LOOKUP: EnumMap<HabitatType, [Class; 20]> =
    EnumMap::from_array([
        // Shadow
        [
            Class::Scout,   Class::Warrior, Class::Warrior, Class::Mage,
            Class::Mage,    Class::Mage,    Class::Scout,   Class::Scout,
            Class::Scout,   Class::Warrior, Class::Mage,    Class::Mage,
            Class::Scout,   Class::Scout,   Class::Warrior, Class::Warrior,
            Class::Mage,    Class::Warrior, Class::Warrior, Class::Scout,
        ],
        // Light
        [
            Class::Warrior, Class::Warrior, Class::Mage,    Class::Mage,
            Class::Scout,   Class::Scout,   Class::Mage,    Class::Warrior,
            Class::Warrior, Class::Mage,    Class::Mage,    Class::Scout,
            Class::Scout,   Class::Mage,    Class::Mage,    Class::Warrior,
            Class::Warrior, Class::Warrior, Class::Mage,    Class::Scout,
        ],
        // Earth
        [
            Class::Warrior, Class::Warrior, Class::Scout,   Class::Scout,
            Class::Warrior, Class::Scout,   Class::Mage,    Class::Mage,
            Class::Warrior, Class::Warrior, Class::Scout,   Class::Warrior,
            Class::Scout,   Class::Scout,   Class::Mage,    Class::Mage,
            Class::Mage,    Class::Warrior, Class::Warrior, Class::Warrior,
        ],
        // Fire
        [
            Class::Scout,   Class::Scout,   Class::Warrior, Class::Mage,
            Class::Mage,    Class::Scout,   Class::Scout,   Class::Mage,
            Class::Warrior, Class::Mage,    Class::Mage,    Class::Scout,
            Class::Scout,   Class::Scout,   Class::Scout,   Class::Scout,
            Class::Mage,    Class::Warrior, Class::Mage,    Class::Warrior,
        ],
        // Water
        [   Class::Mage,    Class::Warrior, Class::Warrior, Class::Warrior,
            Class::Warrior, Class::Scout,   Class::Warrior, Class::Scout,
            Class::Scout,   Class::Warrior, Class::Mage,    Class::Mage,
            Class::Mage,    Class::Warrior, Class::Mage,    Class::Mage,
            Class::Warrior, Class::Mage,    Class::Warrior, Class::Scout,
        ],
    ]);

impl Pets {
    /// Get the current monster we would be fighting, when
    #[cfg(feature = "simulation")]
    pub fn get_exploration_enemy(
        &self,
        habitat: HabitatType,
    ) -> Option<crate::simulate::Monster> {
        let h = &self.habitats[habitat];
        let stage = match h.exploration {
            HabitatExploration::Finished => return None,
            HabitatExploration::Exploring { fights_won, .. } => fights_won,
        };
        crate::simulate::constants::PET_MONSTER
            .get(&habitat)
            .and_then(|a| a.get((stage) as usize))
            .cloned()
    }

    /// Converts the given player pet into a fighter, usable in the simulation.
    /// The given pet does not need to have stats populated to work, since all
    /// stats will be dynamically calculated
    #[cfg(feature = "simulation")]
    #[must_use]
    pub fn pet_to_fighter(
        &self,
        pet: &Pet,
        gladiator: u32,
    ) -> crate::simulate::Fighter {
        let habitat_pets = &self.habitats[pet.element].pets;
        let pack_bonus = habitat_pets
            .iter()
            .map(|a| match a.level {
                0 => 0.0,
                _ => 0.05,
            })
            .sum::<f64>();

        let level_bonus = habitat_pets
            .iter()
            .map(|p| match p.level {
                ..100 => 0.0,
                100..150 => 0.05,
                150..200 => 0.75,
                200.. => 0.1,
            })
            .sum::<f64>();

        let habitat_idx = habitat_pets
            .iter()
            .position(|a| a.id == pet.id)
            .unwrap_or(0);

        let base_stat =
            PET_BASE_STAT_ARRAY.get(habitat_idx).copied().unwrap_or(0);
        let high_stat = (f64::from(base_stat * (u32::from(pet.level) + 1))
            * (1.0 + pack_bonus + level_bonus))
            .floor();
        let low_stat = (0.5 * high_stat).round();
        let luck = (0.75 * high_stat).round();
        let con = high_stat;

        let class = *PET_CLASS_LOOKUP[pet.element]
            .get(habitat_idx)
            .unwrap_or(&Class::Warrior);

        let (str, dex, int) = match class {
            Class::Warrior => (high_stat, low_stat, low_stat),
            Class::Mage => (low_stat, low_stat, high_stat),
            _ => (low_stat, high_stat, low_stat),
        };

        #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
        let pet_fighter = crate::simulate::UpgradeableFighter {
            name: format!(
                "{:?} pet #{} ({}) ",
                pet.element,
                pet.id,
                habitat_idx + 1
            )
            .into(),
            class,
            level: pet.level,
            attribute_basis: EnumMap::from_array([
                str as u32,
                dex as u32,
                int as u32,
                con as u32,
                luck as u32,
            ]),
            is_companion: false,
            pet_attribute_bonus_perc: EnumMap::default(),
            equipment: Equipment::default(),
            active_potions: Default::default(),
            portal_hp_bonus: 0,
            portal_dmg_bonus: 0,
            gladiator,
        };
        (&pet_fighter).into()
    }
}

#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// A single pet habitat (e.g. Shadow, Light, Earth, Fire, Water).
pub struct Habitat {
    /// The state of the exploration of this habitat
    pub exploration: HabitatExploration,
    /// The amount of fruits you have for this class
    pub fruits: u16,
    /// Has this habitat already fought an opponent today. If so, they can not
    /// do this until the next day
    pub battled_opponent: bool,
    /// All the different pets you can collect in this habitat
    pub pets: [Pet; PETS_PER_HABITAT],
}

/// Represents the current state of the habitat exploration
#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum HabitatExploration {
    #[default]
    /// Explored/won all 20 habitat battles. This means you can no longer fight
    /// in the habitat
    Finished,
    /// The habitat has not yet been fully explored
    Exploring {
        /// The amount of pets you have already won fights against (explored)
        /// 0..=19
        fights_won: u32,
        /// The level of the next habitat exploration fight
        next_fight_lvl: u16,
    },
}

#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// An opponent player for pet `PvP` battles.
pub struct PetOpponent {
    /// All the monsters, that the player has seen already. I have only checked
    pub id: PlayerId,
    /// The number of pets the opponent has in total.
    pub pet_count: u32,
    /// The total sum of pet levels of the opponent.
    pub level_total: u32,
    /// The next time a battle against this opponent will cost no mushroom
    pub next_free_battle: Option<DateTime<Local>>,
    /// The time the opponent was chosen
    pub reroll_date: Option<DateTime<Local>>,
    /// The element / habitat type defending in this battle, if known.
    pub habitat: Option<HabitatType>,
}

impl Pets {
    pub(crate) fn update(
        &mut self,
        data: &Vals<'_>,
        server_time: ServerTime,
    ) -> Result<(), SFError> {
        data.ignore(0..2, "unknown pet values");
        let mut pet_id = 0;
        for (element_idx, element) in [
            HabitatType::Shadow,
            HabitatType::Light,
            HabitatType::Earth,
            HabitatType::Fire,
            HabitatType::Water,
        ]
        .into_iter()
        .enumerate()
        {
            let info = self.habitats.get_mut(element);
            let explored = data.u32_or(210 + element_idx, 20);
            info.exploration = if explored == 20 {
                HabitatExploration::Finished
            } else {
                let next_lvl = data.u16_or(238 + element_idx, 1_000);
                HabitatExploration::Exploring {
                    fights_won: explored,
                    next_fight_lvl: next_lvl,
                }
            };
            for (pet_pos, pet) in info.pets.iter_mut().enumerate() {
                pet_id += 1;
                pet.id = pet_id;
                pet.level = data.u16_or((pet_id + 1) as usize, 0);
                pet.fruits_today = data.u16_or((pet_id + 109) as usize, 0);
                pet.element = element;
                pet.can_be_found =
                    pet.level == 0 && explored as usize >= pet_pos;
            }
            info.battled_opponent = data.i64(223 + element_idx)? == 1;
        }
        // Next-fight levels are only meaningful for habitats that are still
        // being explored. Ignore them all for finished habitats.
        data.ignore(238..243, "unused next exploration levels");

        data.ignore(102, "unused pet value");
        self.total_collected = data.u16_or(103, 0);
        data.ignore(104..110, "unused pet values");

        self.opponent.id = data.u32_or(231, 0);
        let raw_next_free = data.i64(232)?;
        self.opponent.next_free_battle =
            server_time.convert_to_local(raw_next_free, "next free pet fight");
        self.rank = data.u32_or(233, 0);
        self.honor = data.u32_or(234, 0);
        self.opponent.pet_count = data.u32_or(235, 0);
        let raw_level_total = data.i64(236)?;
        self.opponent.level_total = u32::try_from(raw_level_total)
            .unwrap_or_else(|_| {
                warn!(
                    "Invalid value for pet enemy lvl total in server \
                     response: {raw_level_total}"
                );
                0
            });
        let raw_reroll = data.i64(237)?;
        self.opponent.reroll_date =
            server_time.convert_to_local(raw_reroll, "pet enemy reroll date");
        data.ignore(215..223, "unused pet exploration values");
        data.ignore(228..231, "unused pet opponent values");
        data.ignore(243..250, "unused pet values");

        // The attribute bonus block always starts at 250. Missing trailing
        // values leave the previously parsed values intact.
        for (idx, bonus) in self.atr_bonus.as_mut_slice().iter_mut().enumerate()
        {
            let pos = 250 + idx;
            if pos < data.len() {
                *bonus = data.u32_or(pos, 0);
            }
        }
        data.ignore(255..data.len(), "extra pet values");
        Ok(())
    }

    pub(crate) fn update_pet_stat(&mut self, data: &Vals<'_>) {
        match PetStats::parse(data) {
            Ok(ps) => {
                let idx = ps.id;
                if let Some(pet) =
                    self.habitats.get_mut(ps.element).pets.get_mut(idx % 20)
                {
                    pet.stats = Some(ps);
                }
            }
            Err(e) => {
                error!("Could not parse pet stats: {e}");
            }
        }
    }
}

#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// A single pet within a habitat.
pub struct Pet {
    /// The unique id of this pet accross all habitats (1..=101)
    pub id: u32,
    /// The level of this pet, or 0 if not yet unlocked.
    pub level: u16,
    /// The amount of fruits this pet got today
    pub fruits_today: u16,
    /// The habitat / element this pet belongs to.
    pub element: HabitatType,
    /// This is None until you look at your pets again
    pub stats: Option<PetStats>,
    /// Check if this pet can be found already
    pub can_be_found: bool,
}

#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// Detailed attributes and combat statistics for a specific pet.
pub struct PetStats {
    /// All the monsters, that the player has seen already. I have only checked
    pub id: usize,
    /// The level of the pet.
    pub level: u16,
    /// Total armor value.
    pub armor: u16,
    /// The class the item has and thus the wearer must have
    pub class: Class,
    /// Primary attributes of the pet.
    pub attributes: EnumMap<AttributeType, u32>,
    /// Bonus attributes granted by the pet pack.
    pub bonus_attributes: EnumMap<AttributeType, u32>,
    /// Minimum attack damage.
    pub min_damage: u16,
    /// Maximum attack damage.
    pub max_damage: u16,
    /// Elemental habitat of the pet.
    pub element: HabitatType,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Enum, EnumIter, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// Information about all the different habitats
pub enum HabitatType {
    #[default]
    /// Shadow element (Constitution).
    Shadow = 0,
    /// Light element (Dexterity).
    Light = 1,
    /// Earth element (Intelligence).
    Earth = 2,
    /// Fire element (Luck).
    Fire = 3,
    /// Water element (Strength).
    Water = 4,
}

impl From<HabitatType> for AttributeType {
    fn from(value: HabitatType) -> Self {
        match value {
            HabitatType::Water => AttributeType::Strength,
            HabitatType::Light => AttributeType::Dexterity,
            HabitatType::Earth => AttributeType::Intelligence,
            HabitatType::Shadow => AttributeType::Constitution,
            HabitatType::Fire => AttributeType::Luck,
        }
    }
}

impl HabitatType {
    pub(crate) fn from_pet_id(id: i64) -> Option<Self> {
        Some(match id {
            1..=20 => HabitatType::Shadow,
            21..=40 => HabitatType::Light,
            41..=60 => HabitatType::Earth,
            61..=80 => HabitatType::Fire,
            81..=100 => HabitatType::Water,
            _ => return None,
        })
    }

    pub(crate) fn from_typ_id(id: i64) -> Option<Self> {
        Some(match id {
            1 => HabitatType::Shadow,
            2 => HabitatType::Light,
            3 => HabitatType::Earth,
            4 => HabitatType::Fire,
            5 => HabitatType::Water,
            _ => return None,
        })
    }
}

impl PetStats {
    pub(crate) fn parse(data: &Vals<'_>) -> Result<Self, SFError> {
        let pet_id: usize = data.usize_or(0, 0);
        let level = data.u16_or(1, 0);
        let armor = data.u16_or(2, 0);
        let raw_class = data.i64(3)?;
        let min_damage = data.u16_or(14, 0);
        let max_damage = data.u16_or(15, 0);
        let raw_element = data.i64(16)?;

        let mut attributes = EnumMap::default();
        for (idx, val) in attributes.as_mut_slice().iter_mut().enumerate() {
            *val = data.u32_or(4 + idx, 0);
        }
        let mut bonus_attributes = EnumMap::default();
        for (idx, val) in bonus_attributes.as_mut_slice().iter_mut().enumerate()
        {
            *val = data.u32_or(9 + idx, 0);
        }
        data.ignore(17..data.len(), "extra pet stat values");

        let class = FromPrimitive::from_i64(raw_class).ok_or_else(|| {
            SFError::ParsingError(format!("{}: {}", "pet class", raw_class))
        })?;
        let element = match raw_element {
            0 => HabitatType::from_pet_id(i64::try_from(pet_id).unwrap_or(0))
                .ok_or_else(|| {
                SFError::ParsingError(format!("{}: {}", "det pet typ", pet_id))
            })?,
            x => HabitatType::from_typ_id(x).ok_or_else(|| {
                SFError::ParsingError(format!("{}: {}", "det pet typ", x))
            })?,
        };

        Ok(Self {
            id: pet_id,
            level,
            armor,
            class,
            min_damage,
            max_damage,
            element,
            attributes,
            bonus_attributes,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// A pending feature unlock received from the server.
pub struct Unlockable {
    /// Something like `Dungeon-key`
    pub main_ident: i64,
    /// Would be a specification of the main ident like for which dungeon
    pub sub_ident: i64,
}

impl Unlockable {
    pub(crate) fn parse(data: &Vals<'_>) -> Result<Vec<Unlockable>, SFError> {
        let pair_count = data.len() / 2;
        let mut unlockables = Vec::with_capacity(pair_count);
        for pair in data.window(0..pair_count * 2).chunks(2) {
            let main_ident = pair.i64(0)?;
            let sub_ident = pair.i64(1)?;
            if main_ident != 0 {
                unlockables.push(Unlockable {
                    main_ident,
                    sub_ident,
                });
            }
        }
        data.ignore(
            pair_count * 2..data.len(),
            "odd trailing unlockable value",
        );
        Ok(unlockables)
    }
}

/// The current progress towards all achievements
#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Achievements(pub Vec<Achievement>);

impl Achievements {
    pub(crate) fn update(&mut self, data: &Vals<'_>) -> Result<(), SFError> {
        self.0.clear();
        if !data.len().is_multiple_of(2) {
            warn!("achievement data has the wrong length: {}", data.len());
            return Ok(());
        }

        let total_count = data.len() / 2;
        for i in 0..total_count {
            self.0.push(Achievement {
                achieved: data.i64(i)? == 1,
                progress: data.i64(i + total_count)?,
            });
        }
        Ok(())
    }

    /// The amount of achievements, that have been earned
    #[must_use]
    pub fn owned(&self) -> u32 {
        self.0.iter().map(|a| u32::from(a.achieved)).sum()
    }
}

/// A small challenge you can complete in the game
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Achievement {
    /// Whether or not this achievement has been completed
    pub achieved: bool,
    /// The progress of doing this achievement
    pub progress: i64,
}

/// Contains all the items & monsters you have found in the scrapbook
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ScrapBook {
    /// All the items, that this player has already collected. To check if an
    /// item is in this, you should call `equipment_ident()` on an item and see
    /// if this item contains that
    pub items: HashSet<EquipmentIdent>,
    /// All the monsters, that the player has seen already. I have only checked
    /// this once, but this should match the tavern monster id.
    // TODO: Dungeon monster ids?
    pub monster: HashSet<u16>,
}

impl ScrapBook {
    // 99% based on Hubert Lipińskis Code
    // https://github.com/HubertLipinski/sfgame-scrapbook-helper
    pub(crate) fn parse(data: &Vals<'_>) -> Option<ScrapBook> {
        let val = data.str(0).ok()?;
        data.ignore(1..data.len(), "extra scrapbook values");
        let text = base64::Engine::decode(
            &base64::engine::general_purpose::URL_SAFE,
            val,
        )
        .ok()?;
        if text.iter().all(|a| *a == 0) {
            return None;
        }

        let mut index = 0;
        let mut items = HashSet::new();
        let mut monster = HashSet::new();

        for byte in text {
            for bit_pos in (0..=7).rev() {
                index += 1;
                let is_owned = ((byte >> bit_pos) & 1) == 1;
                if !is_owned {
                    continue;
                }
                if index < 801 {
                    // Monster
                    monster.insert(index.try_into().unwrap_or_default());
                } else if let Some(ident) = parse_scrapbook_item(index) {
                    // Items
                    if !items.insert(ident) {
                        error!(
                            "Two scrapbook positions parsed to the same \
                             ident: {index}"
                        );
                    }
                } else {
                    error!("Owned, but not parsed: {index}");
                }
            }
        }
        Some(ScrapBook { items, monster })
    }
}

/// The identification of items in the scrapbook
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct EquipmentIdent {
    /// The class the item has and thus the wearer must have
    pub class: Option<Class>,
    /// The position at which the item is worn
    pub typ: EquipmentSlot,
    /// The model id, this is basically the "name"" of the item
    pub model_id: u16,
    /// The color variation of this item
    pub color: u8,
}

#[allow(clippy::to_string_trait_impl)]
impl ToString for EquipmentIdent {
    fn to_string(&self) -> String {
        let item_typ = self.typ.raw_id();
        let model_id = self.model_id;
        let color = self.color;

        if let Some(class) = self.class {
            let ci = class as u8 + 1;
            format!("itm{item_typ}_{model_id}_{color}_{ci}")
        } else {
            format!("itm{item_typ}_{model_id}_{color}")
        }
    }
}

#[allow(clippy::enum_glob_use)]
fn parse_scrapbook_item(item_idx: i64) -> Option<EquipmentIdent> {
    use Class::*;
    use EquipmentSlot::*;
    let slots: [(_, _, _, &[_]); 44] = [
        (801..1011, Amulet, None, &[]),
        (1011..1051, Amulet, None, &[]),
        (1051..1211, Ring, None, &[]),
        (1211..1251, Ring, None, &[]),
        (1251..1325, Talisman, None, &[]),
        (1325..1365, Talisman, None, &[]),
        (1365..1665, Weapon, Some(Warrior), &[]),
        (1665..1705, Weapon, Some(Warrior), &[]),
        (1705..1805, Shield, Some(Warrior), &[]),
        (1805..1845, Shield, Some(Warrior), &[]),
        (1845..1945, BreastPlate, Some(Warrior), &[]),
        (1945..1985, BreastPlate, Some(Warrior), &[1954, 1955]),
        (1985..2085, FootWear, Some(Warrior), &[]),
        (2085..2125, FootWear, Some(Warrior), &[2094, 2095]),
        (2125..2225, Gloves, Some(Warrior), &[]),
        (2225..2265, Gloves, Some(Warrior), &[2234, 2235]),
        (2265..2365, Hat, Some(Warrior), &[]),
        (2365..2405, Hat, Some(Warrior), &[2374, 2375]),
        (2405..2505, Belt, Some(Warrior), &[]),
        (2505..2545, Belt, Some(Warrior), &[2514, 2515]),
        (2545..2645, Weapon, Some(Mage), &[]),
        (2645..2685, Weapon, Some(Mage), &[]),
        (2685..2785, BreastPlate, Some(Mage), &[]),
        (2785..2825, BreastPlate, Some(Mage), &[2794, 2795]),
        (2825..2925, FootWear, Some(Mage), &[]),
        (2925..2965, FootWear, Some(Mage), &[2934, 2935]),
        (2965..3065, Gloves, Some(Mage), &[]),
        (3065..3105, Gloves, Some(Mage), &[3074, 3075]),
        (3105..3205, Hat, Some(Mage), &[]),
        (3205..3245, Hat, Some(Mage), &[3214, 3215]),
        (3245..3345, Belt, Some(Mage), &[]),
        (3345..3385, Belt, Some(Mage), &[3354, 3355]),
        (3385..3485, Weapon, Some(Scout), &[]),
        (3485..3525, Weapon, Some(Scout), &[]),
        (3525..3625, BreastPlate, Some(Scout), &[]),
        (3625..3665, BreastPlate, Some(Scout), &[3634, 3635]),
        (3665..3765, FootWear, Some(Scout), &[]),
        (3765..3805, FootWear, Some(Scout), &[3774, 3775]),
        (3805..3905, Gloves, Some(Scout), &[]),
        (3905..3945, Gloves, Some(Scout), &[3914, 3915]),
        (3945..4045, Hat, Some(Scout), &[]),
        (4045..4085, Hat, Some(Scout), &[4054, 4055]),
        (4085..4185, Belt, Some(Scout), &[]),
        (4185..4225, Belt, Some(Scout), &[4194, 4195]),
    ];

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    for (pos, (range, typ, class, ignore)) in slots.into_iter().enumerate() {
        if !range.contains(&item_idx) {
            continue;
        }
        if ignore.contains(&item_idx) {
            return None;
        }

        let is_epic = pos % 2 == 1;
        let relative_pos = item_idx - range.start + 1;

        let color = match relative_pos % 10 {
            _ if typ == Talisman || is_epic => 1,
            0 => 5,
            1..=5 => relative_pos % 10,
            _ => relative_pos % 10 - 5,
        } as u8;

        let model_id = match () {
            () if is_epic => relative_pos + 49,
            () if typ == Talisman => relative_pos,
            () if relative_pos % 5 != 0 => relative_pos / 5 + 1,
            () => relative_pos / 5,
        } as u16;

        // The slot table only stores the start of each section, so reserved
        // gaps inherit the previous section's formula. For talismans and
        // warrior weapons that reaches into the epic band and would collide
        // with the real epics right after it. Drop those positions instead of
        // letting them shadow the correct ident.
        if !is_epic && model_id >= EPIC_MODEL_START {
            return None;
        }

        return Some(EquipmentIdent {
            class,
            typ,
            model_id,
            color,
        });
    }
    None
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]

    use super::*;

    const GTSAVE_FULL: &str = concat!(
        "5/1700000001/1700000002/7/1234/1700000005/1/9/",
        "1/2/3/1/0/1/100/200/300/",
        "60/120/180/10/20/30/",
        "4/1/45/50/11/ignored/22/ignored/ignored",
    );

    fn full_hellevator() -> Hellevator {
        let data = Vals::from(GTSAVE_FULL);
        let mut hellevator = Hellevator::default();
        hellevator.update(&data, ServerTime::default());
        data.assert_all_read();
        hellevator
    }

    #[test]
    fn event_time_handles_full_truncated_and_extra_values() {
        let server_time = ServerTime::default();
        let expected_start = server_time
            .convert_to_local(1_700_000_000, "test event start")
            .unwrap();
        let expected_end = server_time
            .convert_to_local(1_700_000_100, "test event end")
            .unwrap();
        let expected_collect_end = server_time
            .convert_to_local(1_700_000_200, "test collect end")
            .unwrap();
        let mut event = HellevatorEvent::default();

        let full = Vals::from("1700000000/1700000100/ignored/1700000200");
        event.update_time(&full, server_time);
        full.assert_all_read();
        assert_eq!(event.start.as_ref(), Some(&expected_start));
        assert_eq!(event.end.as_ref(), Some(&expected_end));
        assert_eq!(
            event.collect_time_end.as_ref(),
            Some(&expected_collect_end)
        );

        let truncated = Vals::from("1700000000");
        event.update_time(&truncated, server_time);
        truncated.assert_all_read();
        assert_eq!(event.start.as_ref(), Some(&expected_start));
        assert_eq!(event.end, None);
        assert_eq!(event.collect_time_end, None);

        let extra = Vals::from(
            "1700000000/1700000100/ignored/1700000200/extra/malformed",
        );
        event.update_time(&extra, server_time);
        extra.assert_all_read();
        assert_eq!(event.start.as_ref(), Some(&expected_start));
        assert_eq!(event.end.as_ref(), Some(&expected_end));
        assert_eq!(
            event.collect_time_end.as_ref(),
            Some(&expected_collect_end)
        );
    }

    #[test]
    fn monster_parsing_handles_valid_malformed_and_missing_fields() {
        let valid = Vals::from("42/12/2/extra");
        let monster = HellevatorMonster::parse(&valid).unwrap();
        valid.assert_all_read();
        assert_eq!(monster.id, 42);
        assert_eq!(monster.level, 12);
        assert_eq!(monster.typ, HellevatorMonsterElement::Cold);

        for raw in ["", "malformed/12/2/extra"] {
            let malformed = Vals::from(raw);
            assert!(HellevatorMonster::parse(&malformed).is_none());
            malformed.assert_all_read();
        }

        let missing = Vals::from("42");
        let monster = HellevatorMonster::parse(&missing).unwrap();
        missing.assert_all_read();
        assert_eq!(monster.id, 42);
        assert_eq!(monster.level, 0);
        assert_eq!(monster.typ, HellevatorMonsterElement::Unknown);

        let unknown_type = Vals::from("42/12/999/extra");
        let monster = HellevatorMonster::parse(&unknown_type).unwrap();
        unknown_type.assert_all_read();
        assert_eq!(monster.typ, HellevatorMonsterElement::Unknown);
    }

    #[test]
    fn treat_bonus_parsing_handles_valid_short_and_malformed_values() {
        let valid = Vals::from("14/25/extra");
        let bonus = HellevatorTreatBonus::parse(&valid).unwrap();
        valid.assert_all_read();
        assert_eq!(bonus.typ, HellevatorTreatBonusType::ExtraDamage);
        assert_eq!(bonus.amount, 25);

        let short = Vals::from("14");
        assert!(HellevatorTreatBonus::parse(&short).is_none());
        short.assert_all_read();

        let malformed = Vals::from("999/not-a-number/extra");
        let bonus = HellevatorTreatBonus::parse(&malformed).unwrap();
        malformed.assert_all_read();
        assert_eq!(bonus.typ, HellevatorTreatBonusType::Unknown);
        assert_eq!(bonus.amount, 0);
    }

    #[test]
    fn daily_reward_parsing_handles_full_short_and_malformed_values() {
        let full = Vals::from("10/20/2/3/4/500/600/700/800/900/extra");
        let reward = HellevatorDailyReward::parse(&full).unwrap();
        full.assert_all_read();
        assert_eq!(reward.start_level, 10);
        assert_eq!(reward.end_level, 20);
        assert_eq!(reward.gold_chests, 2);
        assert_eq!(reward.fortress_chests, 3);
        assert_eq!(reward.blacksmith_chests, 4);
        assert_eq!(reward.silver, 500);
        assert_eq!(reward.wood, 600);
        assert_eq!(reward.stone, 700);
        assert_eq!(reward.arcane, 800);
        assert_eq!(reward.metal, 900);
        assert!(reward.claimable());

        let short = Vals::from("10/20/2");
        assert!(HellevatorDailyReward::parse(&short).is_none());
        short.assert_all_read();

        let malformed = Vals::from("bad/20/-1/3/-2/-3/bad/700/800/900/extra");
        let reward = HellevatorDailyReward::parse(&malformed).unwrap();
        malformed.assert_all_read();
        assert_eq!(reward.start_level, 0);
        assert_eq!(reward.end_level, 20);
        assert_eq!(reward.gold_chests, 0);
        assert_eq!(reward.fortress_chests, 3);
        assert_eq!(reward.blacksmith_chests, 0);
        assert_eq!(reward.silver, 0);
        assert_eq!(reward.wood, 0);
        assert_eq!(reward.stone, 700);
        assert_eq!(reward.arcane, 800);
        assert_eq!(reward.metal, 900);
    }

    #[test]
    fn full_hellevator_save_parses_all_modeled_fields() {
        let server_time = ServerTime::default();
        let data = Vals::from(GTSAVE_FULL);
        assert_eq!(data.len(), 32);
        let mut hellevator = Hellevator::default();
        hellevator.update(&data, server_time);
        data.assert_all_read();

        assert_eq!(hellevator.key_cards, 5);
        assert_eq!(hellevator.current_floor, 7);
        assert_eq!(hellevator.points, 1234);
        assert!(hellevator.has_final_reward);
        assert_eq!(hellevator.own_best_floor, 9);
        let expected_next_card = server_time
            .convert_to_local(1_700_000_001, "test next card")
            .unwrap();
        let expected_reset = server_time
            .convert_to_local(1_700_000_002, "test reset")
            .unwrap();
        let expected_contrib = server_time
            .convert_to_local(1_700_000_005, "test contribution start")
            .unwrap();
        assert_eq!(
            hellevator.next_card_generated.as_ref(),
            Some(&expected_next_card)
        );
        assert_eq!(hellevator.next_reset.as_ref(), Some(&expected_reset));
        assert_eq!(
            hellevator.start_contrib_date.as_ref(),
            Some(&expected_contrib)
        );

        assert_eq!(
            hellevator.shop_items[0].typ,
            HellevatorTreatType::ChocolateChilliPepper
        );
        assert_eq!(
            hellevator.shop_items[1].typ,
            HellevatorTreatType::PeppermintChocolate
        );
        assert_eq!(
            hellevator.shop_items[2].typ,
            HellevatorTreatType::Electroshock
        );
        assert!(hellevator.shop_items[0].is_special);
        assert!(!hellevator.shop_items[1].is_special);
        assert!(hellevator.shop_items[2].is_special);
        assert_eq!(hellevator.shop_items[0].price, 100);
        assert_eq!(hellevator.shop_items[1].price, 200);
        assert_eq!(hellevator.shop_items[2].price, 300);
        assert_eq!(hellevator.shop_items[0].duration, 60);
        assert_eq!(hellevator.shop_items[1].duration, 120);
        assert_eq!(hellevator.shop_items[2].duration, 180);
        assert_eq!(hellevator.shop_items[0].effect_strength, 10);
        assert_eq!(hellevator.shop_items[1].effect_strength, 20);
        assert_eq!(hellevator.shop_items[2].effect_strength, 30);

        let current = hellevator.current_treat.as_ref().unwrap();
        assert_eq!(current.typ, HellevatorTreatType::ChillIceCream);
        assert!(current.is_special);
        assert_eq!(current.price, 0);
        assert_eq!(current.duration, 45);
        assert_eq!(current.effect_strength, 50);
        assert_eq!(hellevator.earned_today, 11);
        assert_eq!(hellevator.earned_yesterday, 22);
    }

    #[test]
    fn malformed_hellevator_save_defaults_and_clears_stale_state() {
        let mut hellevator = full_hellevator();
        let raw = vec!["malformed"; 32].join("/");
        let data = Vals::from(raw.as_str());
        hellevator.update(&data, ServerTime::default());
        data.assert_all_read();

        assert_eq!(hellevator.key_cards, 0);
        assert_eq!(hellevator.current_floor, 0);
        assert_eq!(hellevator.points, 0);
        assert!(!hellevator.has_final_reward);
        assert_eq!(hellevator.own_best_floor, 0);
        assert_eq!(hellevator.next_card_generated, None);
        assert_eq!(hellevator.next_reset, None);
        assert_eq!(hellevator.start_contrib_date, None);
        assert_eq!(hellevator.earned_today, 0);
        assert_eq!(hellevator.earned_yesterday, 0);
        assert!(hellevator.current_treat.is_none());
        for shop_item in &hellevator.shop_items {
            assert_eq!(shop_item.typ, HellevatorTreatType::Unknown);
            assert!(!shop_item.is_special);
            assert_eq!(shop_item.price, u32::MAX);
            assert_eq!(shop_item.duration, 0);
            assert_eq!(shop_item.effect_strength, 0);
        }
    }

    #[test]
    fn truncated_hellevator_save_defaults_and_clears_stale_state() {
        let server_time = ServerTime::default();
        let mut hellevator = full_hellevator();
        let data = Vals::from("8/1700000101");
        hellevator.update(&data, server_time);
        data.assert_all_read();

        assert_eq!(hellevator.key_cards, 8);
        let expected_next_card = server_time
            .convert_to_local(1_700_000_101, "test truncated next card")
            .unwrap();
        assert_eq!(
            hellevator.next_card_generated.as_ref(),
            Some(&expected_next_card)
        );
        assert_eq!(hellevator.next_reset, None);
        assert_eq!(hellevator.start_contrib_date, None);
        assert_eq!(hellevator.current_floor, 0);
        assert_eq!(hellevator.points, 0);
        assert!(!hellevator.has_final_reward);
        assert_eq!(hellevator.own_best_floor, 0);
        assert_eq!(hellevator.earned_today, 0);
        assert_eq!(hellevator.earned_yesterday, 0);
        assert!(hellevator.current_treat.is_none());
        for shop_item in &hellevator.shop_items {
            assert_eq!(shop_item.typ, HellevatorTreatType::Unknown);
            assert_eq!(shop_item.price, u32::MAX);
        }
    }

    #[test]
    fn raid_participants_update_today_yesterday_and_ignore_odd_tail() {
        let mut hellevator = Hellevator {
            guild_raid_floors: vec![
                HellevatorRaidFloor {
                    today_assigned: vec!["old-today-0".to_owned()],
                    yesterday_assigned: vec!["old-yesterday-0".to_owned()],
                    ..Default::default()
                },
                HellevatorRaidFloor {
                    today_assigned: vec!["old-today-1".to_owned()],
                    yesterday_assigned: vec!["old-yesterday-1".to_owned()],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        let today = Vals::from("Alice/2/Bob/1/Carol/4/unpaired");
        hellevator.update_raid_participants(&today, |floor| {
            &mut floor.today_assigned
        });
        today.assert_all_read();
        assert_eq!(hellevator.guild_raid_floors.len(), 4);
        assert_eq!(
            hellevator.guild_raid_floors[0].today_assigned,
            vec!["Bob".to_owned()]
        );
        assert_eq!(
            hellevator.guild_raid_floors[1].today_assigned,
            vec!["Alice".to_owned()]
        );
        assert_eq!(
            hellevator.guild_raid_floors[2].today_assigned,
            Vec::<String>::new()
        );
        assert_eq!(
            hellevator.guild_raid_floors[3].today_assigned,
            vec!["Carol".to_owned()]
        );
        assert_eq!(
            hellevator.guild_raid_floors[0].yesterday_assigned,
            vec!["old-yesterday-0".to_owned()]
        );
        assert_eq!(
            hellevator.guild_raid_floors[1].yesterday_assigned,
            vec!["old-yesterday-1".to_owned()]
        );

        let yesterday = Vals::from("Dave/3/Eve/2/unpaired");
        hellevator.update_raid_participants(&yesterday, |floor| {
            &mut floor.yesterday_assigned
        });
        yesterday.assert_all_read();
        assert_eq!(hellevator.guild_raid_floors.len(), 4);
        assert_eq!(
            hellevator.guild_raid_floors[0].yesterday_assigned,
            Vec::<String>::new()
        );
        assert_eq!(
            hellevator.guild_raid_floors[1].yesterday_assigned,
            vec!["Eve".to_owned()]
        );
        assert_eq!(
            hellevator.guild_raid_floors[2].yesterday_assigned,
            vec!["Dave".to_owned()]
        );
        assert_eq!(
            hellevator.guild_raid_floors[3].yesterday_assigned,
            Vec::<String>::new()
        );
        assert_eq!(
            hellevator.guild_raid_floors[0].today_assigned,
            vec!["Bob".to_owned()]
        );
        assert_eq!(
            hellevator.guild_raid_floors[1].today_assigned,
            vec!["Alice".to_owned()]
        );
    }

    #[test]
    fn raid_fights_parse_full_data_grow_and_ignore_partial_tail() {
        let server_time = ServerTime::default();
        let mut hellevator = Hellevator {
            guild_raid_floors: vec![HellevatorRaidFloor {
                today_assigned: vec!["keep".to_owned()],
                ..Default::default()
            }],
            ..Default::default()
        };
        let full =
            Vals::from("1700000200/1700000201/99/1/2/10/20/88/3/4/30/40");
        hellevator.update_raid_fights(&full, server_time);
        full.assert_all_read();

        let expected_signup = server_time
            .convert_to_local(1_700_000_200, "test raid signup")
            .unwrap();
        let expected_start = server_time
            .convert_to_local(1_700_000_201, "test raid start")
            .unwrap();
        assert_eq!(hellevator.guild_raid_signup_start, expected_signup);
        assert_eq!(hellevator.guild_raid_start, expected_start);
        assert_eq!(hellevator.guild_raid_floors.len(), 2);
        assert_eq!(hellevator.guild_raid_floors[0].today, 1);
        assert_eq!(hellevator.guild_raid_floors[0].yesterday, 2);
        assert_eq!(hellevator.guild_raid_floors[0].point_reward, 10);
        assert_eq!(hellevator.guild_raid_floors[0].silver_reward, 20);
        assert_eq!(hellevator.guild_raid_floors[1].today, 3);
        assert_eq!(hellevator.guild_raid_floors[1].yesterday, 4);
        assert_eq!(hellevator.guild_raid_floors[1].point_reward, 30);
        assert_eq!(hellevator.guild_raid_floors[1].silver_reward, 40);
        assert_eq!(
            hellevator.guild_raid_floors[0].today_assigned,
            vec!["keep".to_owned()]
        );

        hellevator.guild_raid_floors[1].today_assigned =
            vec!["keep-second".to_owned()];
        let partial = Vals::from("0/0/99/5/6/7/8/9/tail");
        hellevator.update_raid_fights(&partial, server_time);
        partial.assert_all_read();
        assert_eq!(
            hellevator.guild_raid_signup_start,
            DateTime::<Local>::default()
        );
        assert_eq!(hellevator.guild_raid_start, DateTime::<Local>::default());
        assert_eq!(hellevator.guild_raid_floors.len(), 2);
        assert_eq!(hellevator.guild_raid_floors[0].today, 5);
        assert_eq!(hellevator.guild_raid_floors[0].yesterday, 6);
        assert_eq!(hellevator.guild_raid_floors[0].point_reward, 7);
        assert_eq!(hellevator.guild_raid_floors[0].silver_reward, 8);
        assert_eq!(hellevator.guild_raid_floors[1].today, 0);
        assert_eq!(hellevator.guild_raid_floors[1].yesterday, 0);
        assert_eq!(hellevator.guild_raid_floors[1].point_reward, 0);
        assert_eq!(hellevator.guild_raid_floors[1].silver_reward, 0);
        assert_eq!(
            hellevator.guild_raid_floors[1].today_assigned,
            vec!["keep-second".to_owned()]
        );
    }

    #[test]
    fn monster_rewards_skip_empty_types_warn_flags_and_ignore_partial_tail() {
        let mut hellevator = Hellevator {
            monster_rewards: vec![HellevatorMonsterReward {
                typ: HellevatorMonsterRewardTyp::Unknown,
                amount: 1,
            }],
            ..Default::default()
        };
        let data = Vals::from("0/7/100/4/7/250/11/1/300/tail");
        hellevator.update_monster_rewards(&data);
        data.assert_all_read();

        assert_eq!(hellevator.monster_rewards.len(), 2);
        assert!(matches!(
            hellevator.monster_rewards[0].typ,
            HellevatorMonsterRewardTyp::Silver
        ));
        assert_eq!(hellevator.monster_rewards[0].amount, 250);
        assert!(matches!(
            hellevator.monster_rewards[1].typ,
            HellevatorMonsterRewardTyp::Fruit(HabitatType::Shadow)
        ));
        assert_eq!(hellevator.monster_rewards[1].amount, 300);
    }

    #[test]
    fn brackets_fail_closed_on_any_malformed_entry() {
        let mut hellevator = Hellevator {
            brackets: vec![999],
            ..Default::default()
        };
        let valid = Vals::from("10/20/30");
        hellevator.update_brackets(&valid);
        valid.assert_all_read();
        assert_eq!(hellevator.brackets, vec![10, 20, 30]);

        let data = Vals::from("10/bad/20/-1/30/4294967296");
        hellevator.update_brackets(&data);
        data.assert_all_read();
        assert_eq!(hellevator.brackets, Vec::<u32>::new());
    }

    fn vals_with(fields: &[(usize, &str)], len: usize) -> Vec<String> {
        let mut values = vec!["0".to_owned(); len];
        for &(pos, value) in fields {
            values[pos] = value.to_owned();
        }
        values
    }

    #[test]
    fn witch_update_parses_full_data_enchants_and_extra_tail() {
        let fields = [
            (0, "ignored"),
            (1, "ignored"),
            (2, "50"),
            (3, "100"),
            (4, "2"),
            (5, "ignored"),
            (6, "11"),
            (7, "ignored"),
            (8, "ignored"),
            (9, "31"),
            (10, "ignored"),
            (32, "ignored"),
            (33, "0"),
            (34, "1"),
            (35, "12345"),
            (36, "tail"),
            (37, "tail"),
        ];
        let raw = vals_with(&fields, 38).join("/");
        let data = Vals::from(raw.as_str());
        let mut witch = Witch::default();
        witch.update(&data).unwrap();
        data.assert_all_read();

        assert_eq!(witch.enchantment_price, 12_345);
        assert_eq!(witch.required_item, Some(EquipmentSlot::Weapon));
        assert!(!witch.cauldron_bubbling);
        assert_eq!(witch.progress, 50);
        assert_eq!(
            witch.enchantments[Enchantment::SwordOfVengeance],
            Some(EnchantmentIdent(NonZeroU8::new(1).unwrap()))
        );
        assert_eq!(
            witch.enchantments[Enchantment::MariosBeard],
            Some(EnchantmentIdent(NonZeroU8::new(2).unwrap()))
        );
    }

    #[test]
    fn witch_update_without_required_item_keeps_progress() {
        let fields = [
            (2, "malformed"),
            (3, "malformed"),
            (4, "0"),
            (33, "1"),
            (34, "99"),
            (35, "7"),
        ];
        let raw = vals_with(&fields, 37).join("/");
        let data = Vals::from(raw.as_str());
        let mut witch = Witch {
            cauldron_bubbling: false,
            progress: 77,
            ..Default::default()
        };
        witch.update(&data).unwrap();
        data.assert_all_read();

        assert_eq!(witch.required_item, None);
        assert!(witch.cauldron_bubbling);
        assert_eq!(witch.progress, 77);
        assert_eq!(witch.enchantment_price, 7);
    }

    #[test]
    fn witch_update_maps_all_enchant_ids_and_ignores_unknown() {
        let fields = [
            (4, "9"),
            (6, "11"),
            (9, "41"),
            (12, "101"),
            (15, "999"),
            (18, "21"),
            (21, "31"),
            (24, "51"),
            (27, "61"),
            (30, "71"),
            (33, "1"),
            (35, "1"),
        ];
        let raw = vals_with(&fields, 37).join("/");
        let data = Vals::from(raw.as_str());
        let mut witch = Witch::default();
        witch.update(&data).unwrap();
        data.assert_all_read();

        for (enchant, ident) in [
            (Enchantment::SwordOfVengeance, 1),
            (Enchantment::ManyFeetBoots, 2),
            (Enchantment::RobberBaronRitual, 3),
            // 21 maps to minus_one 20, which is intentionally unassigned.
            (Enchantment::MariosBeard, 6),
            (Enchantment::ShadowOfTheCowboy, 7),
            (Enchantment::AdventurersArchaeologicalAura, 8),
            (Enchantment::ThirstyWanderer, 9),
        ] {
            assert_eq!(
                witch.enchantments[enchant],
                Some(EnchantmentIdent(NonZeroU8::new(ident).unwrap())),
                "wrong ident for {enchant:?}"
            );
        }
        assert_eq!(
            witch.enchantments[Enchantment::UnholyAcquisitiveness],
            None
        );
        assert_eq!(
            witch.enchantments[Enchantment::TheGraveRobbersPrayer],
            None
        );
    }

    #[test]
    fn unlockable_parses_pairs_skips_zero_main_and_ignores_odd_tail() {
        let data = Vals::from("1/2/0/7/8/9/tail");
        let parsed = Unlockable::parse(&data).unwrap();
        data.assert_all_read();
        assert_eq!(
            parsed,
            vec![
                Unlockable {
                    main_ident: 1,
                    sub_ident: 2
                },
                Unlockable {
                    main_ident: 8,
                    sub_ident: 9
                },
            ]
        );
    }

    #[test]
    fn achievements_update_handles_even_odd_and_malformed_data() {
        let mut achievements = Achievements(vec![Achievement {
            achieved: true,
            progress: 99,
        }]);
        let data = Vals::from("1/0/10/20");
        achievements.update(&data).unwrap();
        data.assert_all_read();
        assert_eq!(
            achievements.0,
            vec![
                Achievement {
                    achieved: true,
                    progress: 10
                },
                Achievement {
                    achieved: false,
                    progress: 20
                },
            ]
        );

        let data = Vals::from("1/0/10");
        achievements.update(&data).unwrap();
        assert_eq!(achievements.0, Vec::new());

        let data = Vals::from("1/0/bad/20");
        assert!(achievements.update(&data).is_err());
        data.ignore_all("malformed test data");
    }

    #[test]
    fn scrapbook_parse_handles_valid_invalid_and_all_zero_data() {
        let valid = Vals::from("gAA=/extra");
        let book = ScrapBook::parse(&valid).unwrap();
        valid.assert_all_read();
        assert!(book.monster.contains(&1));

        let invalid = Vals::from("!!!/extra");
        assert!(ScrapBook::parse(&invalid).is_none());
        invalid.assert_all_read();

        let all_zero = Vals::from("AAAAAA==/extra");
        assert!(ScrapBook::parse(&all_zero).is_none());
        all_zero.assert_all_read();
    }

    /// The reserved space after a talisman and a warrior weapon section used
    /// to be mapped to model ids that the epic section right after it already
    /// claimed. Those reserved positions are now dropped, while the epic ones
    /// keep their ident.
    #[test]
    fn scrapbook_reserved_positions_do_not_hit_the_epic_band() {
        // Talismans: reserved 1300..=1324, epic talismans start at 1325.
        assert!(parse_scrapbook_item(1299).is_some());
        assert!(parse_scrapbook_item(1300).is_none());
        assert_eq!(
            parse_scrapbook_item(1325).map(|i| (i.typ, i.model_id, i.color)),
            Some((EquipmentSlot::Talisman, 50, 1))
        );

        // Warrior weapons: reserved 1610..=1664, epic weapons start at 1665.
        assert!(parse_scrapbook_item(1609).is_some());
        assert!(parse_scrapbook_item(1610).is_none());
        assert_eq!(
            parse_scrapbook_item(1665)
                .map(|i| (i.typ, i.class, i.model_id, i.color)),
            Some((EquipmentSlot::Weapon, Some(Class::Warrior), 50, 1))
        );
    }

    /// Every scrapbook position must map to a unique ident; otherwise it is
    /// ambiguous whether a player has collected a given item.
    #[test]
    fn scrapbook_positions_map_to_unique_idents() {
        let mut seen = std::collections::HashMap::new();
        let mut duplicates = Vec::new();

        for index in 801..=4224 {
            let Some(ident) = parse_scrapbook_item(index) else {
                continue;
            };
            if let Some(previous) = seen.insert(ident, index) {
                duplicates.push((previous, index, ident));
            }
        }

        assert!(
            duplicates.is_empty(),
            "scrapbook positions parsed to the same ident: {duplicates:?}"
        );
    }

    /// Scrapbook positions never claim ids from a band the mapping does not
    /// model (the legendary band is not part of it yet).
    #[test]
    fn scrapbook_positions_stay_below_the_legendary_band() {
        for index in 801..=4224 {
            let Some(ident) = parse_scrapbook_item(index) else {
                continue;
            };
            assert!(
                ident.model_id < LEGENDARY_MODEL_START,
                "position {index} parsed to legendary model {}",
                ident.model_id
            );
        }
    }

    #[test]
    fn pets_update_parses_full_layout_and_ignores_exact_gaps() {
        let fields = [
            (2, "5"),
            (4, "7"),
            (103, "42"),
            (110, "3"),
            (210, "5"),
            (211, "20"),
            (223, "1"),
            (231, "77"),
            (232, "1700000000"),
            (233, "12"),
            (234, "34"),
            (235, "5"),
            (236, "678"),
            (237, "1700000001"),
            (238, "100"),
            (250, "1"),
            (251, "2"),
            (252, "3"),
            (253, "4"),
            (254, "5"),
            (255, "tail"),
            (256, "tail"),
        ];
        let raw = vals_with(&fields, 257).join("/");
        let data = Vals::from(raw.as_str());
        let server_time = ServerTime::default();
        let mut pets = Pets::default();
        pets.update(&data, server_time).unwrap();
        data.assert_all_read();

        let shadow = &pets.habitats[HabitatType::Shadow];
        assert_eq!(shadow.pets[0].id, 1);
        assert_eq!(shadow.pets[0].level, 5);
        assert_eq!(shadow.pets[0].fruits_today, 3);
        assert_eq!(shadow.pets[2].level, 7);
        assert!(!shadow.pets[0].can_be_found);
        assert!(shadow.pets[1].can_be_found);
        assert!(!shadow.pets[2].can_be_found);
        assert!(shadow.battled_opponent);
        assert!(matches!(
            shadow.exploration,
            HabitatExploration::Exploring {
                fights_won: 5,
                next_fight_lvl: 100
            }
        ));
        assert!(matches!(
            pets.habitats[HabitatType::Light].exploration,
            HabitatExploration::Finished
        ));

        assert_eq!(pets.total_collected, 42);
        assert_eq!(pets.rank, 12);
        assert_eq!(pets.honor, 34);
        assert_eq!(pets.opponent.id, 77);
        assert_eq!(pets.opponent.pet_count, 5);
        assert_eq!(pets.opponent.level_total, 678);
        assert_eq!(
            pets.opponent.next_free_battle,
            Some(server_time.convert_to_local(1_700_000_000, "test").unwrap())
        );
        assert_eq!(
            pets.opponent.reroll_date,
            Some(server_time.convert_to_local(1_700_000_001, "test").unwrap())
        );
        assert_eq!(pets.atr_bonus[AttributeType::Strength], 1);
        assert_eq!(pets.atr_bonus[AttributeType::Luck], 5);
    }

    #[test]
    fn pets_update_finished_habitats_ignore_next_fight_levels() {
        let fields = [
            (210, "20"),
            (211, "20"),
            (212, "20"),
            (213, "20"),
            (214, "20"),
            (238, "malformed"),
            (239, "malformed"),
            (240, "malformed"),
            (241, "malformed"),
            (242, "malformed"),
        ];
        let raw = vals_with(&fields, 255).join("/");
        let data = Vals::from(raw.as_str());
        let mut pets = Pets::default();
        pets.update(&data, ServerTime::default()).unwrap();
        data.assert_all_read();

        for habitat in pets.habitats.values() {
            assert!(matches!(
                habitat.exploration,
                HabitatExploration::Finished
            ));
        }
    }

    #[test]
    fn pets_update_preserves_bonuses_without_trailing_values() {
        let mut pets = Pets {
            atr_bonus: EnumMap::from_array([9, 9, 9, 9, 9]),
            ..Default::default()
        };
        let fields = [(250, "1"), (251, "2")];
        let raw = vals_with(&fields, 252).join("/");
        let data = Vals::from(raw.as_str());
        pets.update(&data, ServerTime::default()).unwrap();
        data.assert_all_read();

        assert_eq!(pets.atr_bonus[AttributeType::Strength], 1);
        assert_eq!(pets.atr_bonus[AttributeType::Dexterity], 2);
        assert_eq!(pets.atr_bonus[AttributeType::Intelligence], 9);
        assert_eq!(pets.atr_bonus[AttributeType::Constitution], 9);
        assert_eq!(pets.atr_bonus[AttributeType::Luck], 9);

        let mut no_bonuses = Pets {
            atr_bonus: EnumMap::from_array([9, 9, 9, 9, 9]),
            ..Default::default()
        };
        let raw = vals_with(&[], 250).join("/");
        let data = Vals::from(raw.as_str());
        no_bonuses.update(&data, ServerTime::default()).unwrap();
        data.assert_all_read();
        assert_eq!(no_bonuses.atr_bonus, EnumMap::from_array([9, 9, 9, 9, 9]));
    }

    #[test]
    fn pet_stats_parse_reads_all_fields_and_ignores_tail() {
        let data = Vals::from("5/10/20/2/1/2/3/4/5/6/7/8/9/10/11/12/3/tail");
        let stats = PetStats::parse(&data).unwrap();
        data.assert_all_read();

        assert_eq!(stats.id, 5);
        assert_eq!(stats.level, 10);
        assert_eq!(stats.armor, 20);
        assert_eq!(stats.class, Class::Scout);
        assert_eq!(stats.min_damage, 11);
        assert_eq!(stats.max_damage, 12);
        assert_eq!(stats.element, HabitatType::Earth);
        assert_eq!(stats.attributes, EnumMap::from_array([1, 2, 3, 4, 5]));
        assert_eq!(
            stats.bonus_attributes,
            EnumMap::from_array([6, 7, 8, 9, 10])
        );
    }

    #[test]
    fn pet_stats_rejects_unknown_class_and_element() {
        let raw = vals_with(&[(3, "999")], 18).join("/");
        let data = Vals::from(raw.as_str());
        let err = PetStats::parse(&data).unwrap_err();
        data.assert_all_read();
        assert!(matches!(
            err,
            SFError::ParsingError(ref msg) if msg == "pet class: 999"
        ));

        let raw = vals_with(&[(16, "999")], 18).join("/");
        let data = Vals::from(raw.as_str());
        let err = PetStats::parse(&data).unwrap_err();
        data.assert_all_read();
        assert!(matches!(
            err,
            SFError::ParsingError(ref msg) if msg == "det pet typ: 999"
        ));

        let raw = vals_with(&[(0, "0"), (16, "0")], 18).join("/");
        let data = Vals::from(raw.as_str());
        let err = PetStats::parse(&data).unwrap_err();
        data.assert_all_read();
        assert!(matches!(
            err,
            SFError::ParsingError(ref msg) if msg == "det pet typ: 0"
        ));
    }

    #[test]
    fn blacksmith_update_parses_full_truncated_and_invalid_time() {
        let server_time = ServerTime::default();
        let mut blacksmith = Blacksmith::default();
        let data = Vals::from("3/1700000000/tail/tail");
        blacksmith.update(&data, server_time).unwrap();
        data.assert_all_read();
        assert_eq!(blacksmith.dismantle_left, 3);
        assert_eq!(
            blacksmith.last_dismantled,
            Some(server_time.convert_to_local(1_700_000_000, "test").unwrap())
        );

        let data = Vals::from("5/0");
        blacksmith.update(&data, server_time).unwrap();
        data.assert_all_read();
        assert_eq!(blacksmith.dismantle_left, 5);
        assert_eq!(blacksmith.last_dismantled, None);

        let data = Vals::from("5");
        assert!(blacksmith.update(&data, server_time).is_err());
        data.assert_all_read();
    }
}
