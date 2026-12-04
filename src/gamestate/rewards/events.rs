#[cfg(feature = "serde")]
extern crate serde;
use chrono::{DateTime, Local};
use enum_map::{Enum, EnumMap};
use strum::EnumIter;

use super::*;
use crate::{error::SFError, response::Vals};

impl TimedSpecials {
    pub(crate) fn update_advent_calendar(&mut self, data: &Vals<'_>) {
        match data.i64(0) {
            Ok(0) | Err(_) => {
                data.ignore_all("empty or malformed advent calendar");
                self.advent_calendar = None;
            }
            Ok(_) => {
                self.advent_calendar = Some(Reward::parse_vals(data));
            }
        }
    }
}

/// Information about the events active in the tavern
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Events {
    /// All of the events active in the tavern
    pub active: HashSet<Event>,
    /// All of the sales, that are currently active
    pub sales: EnumMap<Sale, bool>,
    /// The time at which all of the events end. Mostly just Sunday 23:59.
    pub ends: Option<DateTime<Local>>,
}

/// A sale, that the server can run on top of the regular events
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumIter, Hash, Enum)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Sale {
    /// The black friday sale, that happens around the end of november.
    BlackFriday,
    /// The pre-christmas sale, that happens around the beginning of december.
    PreChristmas,
}

impl Sale {
    /// Maps the sale name, that the server appends to the `events` response,
    /// to the corresponding sale
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        match name {
            "blackfridaysale" => Some(Self::BlackFriday),
            "prechristmassale" => Some(Self::PreChristmas),

            _ => None,
        }
    }
}

impl RewardChest {
    pub(crate) fn parse(data: &Vals<'_>) -> Result<RewardChest, SFError> {
        let opened = data.i64_or(0, 0) != 0;
        let required_points = data.u32(1)?;
        let reward_count = data.usize(2)?;
        let available = data.len().saturating_sub(3) / 2;
        if reward_count > available {
            return Err(SFError::ParsingError(format!(
                "{}: {}",
                "reward chest count",
                format_args!(
                    "{reward_count} rewards declared, only {available} \
                     available"
                )
            )));
        }

        let mut rewards = Vec::with_capacity(reward_count);
        for pos in 0..reward_count {
            let start = 3 + pos * 2;
            rewards.push(Reward::parse_vals(&data.window(start..start + 2)));
        }
        Ok(RewardChest {
            opened,
            required_points,
            rewards,
        })
    }
}
