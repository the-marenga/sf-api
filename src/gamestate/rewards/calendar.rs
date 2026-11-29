#[cfg(feature = "serde")]
extern crate serde;
use enum_map::EnumMap;
use log::warn;
use strum::IntoEnumIterator;

use super::*;
use crate::{
    error::SFError,
    gamestate::{ServerTime, unlockables::HabitatType},
    response::Vals,
};

impl Wheel {
    pub(crate) fn update(&mut self, data: &Vals<'_>, server_time: ServerTime) {
        data.ignore(0, "unknown wheel value");
        self.spins_today = data.u8_or(1, 0);
        self.next_free_spin = data.server_time_opt(2, server_time);
        data.ignore(3..data.len(), "extra wheel values");
    }

    pub(crate) fn update_result(
        &mut self,
        data: &Vals<'_>,
        upgraded: bool,
    ) -> Result<(), SFError> {
        self.result = Some(WheelReward::parse(data, upgraded)?);
        Ok(())
    }
}

/// A possible reward on the calendar
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CalendarReward {
    /// Note that this is technically correct, but at low levels, these are
    /// often overwritten to silver
    // FIXME: figure out how exactly
    pub typ: CalendarRewardType,
    /// The mount of the type this reward yielded
    pub amount: i64,
}

/// The type of reward gainable by collecting the calendar
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[allow(missing_docs)]
pub enum CalendarRewardType {
    Silver,
    Mushrooms,
    Experience,
    Wood,
    Stone,
    Souls,
    Arcane,
    Runes,
    Item,
    Attribute(AttributeType),
    Fruit(HabitatType),
    Level,
    Potion(PotionType),
    TenQuicksandGlasses,
    LevelUp,
    Unknown,
}

impl CalendarReward {
    pub(crate) fn parse(data: &Vals<'_>) -> CalendarReward {
        let amount = data.i64_or(1, 0);
        let raw_typ = data.i64_or(0, 0);
        let typ = match raw_typ {
            1 => CalendarRewardType::Silver,
            2 => CalendarRewardType::Mushrooms,
            3 => CalendarRewardType::Experience,
            4 => CalendarRewardType::Wood,
            5 => CalendarRewardType::Stone,
            6 => CalendarRewardType::Souls,
            7 => CalendarRewardType::Arcane,
            8 => CalendarRewardType::Runes,
            10 => CalendarRewardType::Item,
            11 => CalendarRewardType::Attribute(AttributeType::Strength),
            12 => CalendarRewardType::Attribute(AttributeType::Dexterity),
            13 => CalendarRewardType::Attribute(AttributeType::Intelligence),
            14 => CalendarRewardType::Attribute(AttributeType::Constitution),
            15 => CalendarRewardType::Attribute(AttributeType::Luck),
            x @ 16..=20 => {
                if let Some(typ) = HabitatType::from_typ_id(x - 15) {
                    CalendarRewardType::Fruit(typ)
                } else {
                    warn!("unknown pet class in c rewards");
                    CalendarRewardType::Unknown
                }
            }
            21 => CalendarRewardType::LevelUp,
            22 => CalendarRewardType::Potion(PotionType::EternalLife),
            23 => CalendarRewardType::TenQuicksandGlasses,
            24 => CalendarRewardType::Potion(PotionType::Strength),
            25 => CalendarRewardType::Potion(PotionType::Dexterity),
            26 => CalendarRewardType::Potion(PotionType::Intelligence),
            27 => CalendarRewardType::Potion(PotionType::Constitution),
            28 => CalendarRewardType::Potion(PotionType::Luck),
            x => {
                warn!("Unknown calendar reward: {x}");
                CalendarRewardType::Unknown
            }
        };

        data.ignore(2..data.len(), "extra calendar reward values");
        CalendarReward { typ, amount }
    }
}

impl Events {
    /// Updates this state from the raw server response for the `events` key
    pub(crate) fn update(&mut self, data: &Vals<'_>, server_time: ServerTime) {
        // The list is normally purely numeric, but the server appends the
        // name of an active sale like `blackfridaysale` to it
        let mut numeric = Vec::new();
        let mut sales = Vec::new();
        for part in data.iter() {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            if let Ok(number) = part.parse() {
                numeric.push(number);
            } else {
                match Sale::from_name(part) {
                    Some(sale) => sales.push(sale),
                    None => warn!("Unknown sale: {part}"),
                }
            }
        }
        if numeric.len() < 8 {
            return;
        }

        // [0] might be the events theme (tavern decoration)?
        self.active.clear();
        let flags = numeric.get(1).copied().unwrap_or_default();
        for (idx, event) in Event::iter().enumerate() {
            if (flags & (1 << idx)) > 0 {
                self.active.insert(event);
            }
        }
        // NOTE: there are two end times, that seem to be identical. I will
        // just guess, that [4] is the correct one and [2] is for the theme
        let end = numeric.get(4).copied().unwrap_or_default();
        self.ends = server_time.convert_to_local(end, "event end");

        self.sales = EnumMap::default();
        for sale in sales {
            self.sales[sale] = true;
        }

        // [3],[5],[6],[7] are just 0, so no idea what they could be
    }
}

pub(crate) fn parse_rewards(vals: &Vals<'_>) -> [RewardChest; 3] {
    let mut start = 0;
    let chests = core::array::from_fn(|_| {
        match RewardChest::parse(&vals.window(start..vals.len())) {
            Ok(chest) => {
                start += 3 + chest.rewards.len() * 2;
                chest
            }
            Err(err) => {
                warn!("Bad task rewards: {err}");
                vals.ignore(
                    start..vals.len(),
                    "unread task rewards after chest error",
                );
                RewardChest::default()
            }
        }
    });
    vals.ignore(start..vals.len(), "extra task reward values");
    chests
}
