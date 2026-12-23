// history.rs
//
// Copyright 2026 Vladimir Kosolapov
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.
//
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io::ErrorKind;
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::{fs, mem};

use gtk::glib;
use serde::{Deserialize, Serialize};
use serde_json::ser::{PrettyFormatter, Serializer};

const LIMIT: usize = 25;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryItem {
    pub ip: String,
    pub mask: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subnets: Option<Vec<(String, u32)>>,
}

impl HistoryItem {
    fn is_planner(&self) -> bool {
        self.subnets.is_some()
    }

    fn is_valid(&self) -> bool {
        self.mask <= 32 && self.ip.parse::<Ipv4Addr>().is_ok()
    }
}

pub struct History {
    path: PathBuf,
    items: Vec<HistoryItem>,
}

impl History {
    pub fn default_path() -> PathBuf {
        glib::user_config_dir().join("netsleuth/history.json")
    }

    pub fn load(path: PathBuf) -> Self {
        let items = match fs::read(&path) {
            Ok(json) => serde_json::from_slice(&json).map_err(|error| error.to_string()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(error.to_string()),
        };
        let mut items: Vec<HistoryItem> = items.unwrap_or_else(|error| {
            glib::g_warning!("netsleuth", "Cannot read {}: {}", path.display(), error);
            Vec::new()
        });
        items.retain(HistoryItem::is_valid);
        Self { path, items }
    }

    pub fn items(&self, planner: bool) -> impl Iterator<Item = &HistoryItem> {
        self.items
            .iter()
            .filter(move |item| item.is_planner() == planner)
    }

    pub fn add(&mut self, item: HistoryItem) {
        let planner = item.is_planner();
        self.put_first(planner, vec![item]);
    }

    pub fn clear(&mut self, planner: bool) -> Vec<HistoryItem> {
        let (removed, kept) = mem::take(&mut self.items)
            .into_iter()
            .partition(|item| item.is_planner() == planner);
        self.items = kept;
        self.save();
        removed
    }

    pub fn restore(&mut self, removed: Vec<HistoryItem>) {
        let Some(planner) = removed.first().map(HistoryItem::is_planner) else {
            return;
        };
        let mut items: Vec<_> = self.items(planner).cloned().collect();
        items.extend(removed);
        self.put_first(planner, items);
    }

    fn put_first(&mut self, planner: bool, newest: Vec<HistoryItem>) {
        let (same, other): (Vec<_>, Vec<_>) = mem::take(&mut self.items)
            .into_iter()
            .partition(|item| item.is_planner() == planner);
        for item in newest.into_iter().chain(same) {
            if self.items.len() < LIMIT && !self.items.contains(&item) {
                self.items.push(item);
            }
        }
        self.items.extend(other);
        self.save();
    }

    pub fn save(&self) {
        let mut json = Vec::new();
        let formatter = PrettyFormatter::with_indent(b"    ");
        self.items
            .serialize(&mut Serializer::with_formatter(&mut json, formatter))
            .expect("strings and numbers always serialize");

        let directory = self.path.parent().expect("history lies in a directory");
        let saved = fs::create_dir_all(directory)
            .map_err(|error| error.to_string())
            .and_then(|()| {
                glib::file_set_contents(&self.path, &json).map_err(|error| error.to_string())
            });
        if let Err(error) = saved {
            glib::g_warning!(
                "netsleuth",
                "Cannot save {}: {}",
                self.path.display(),
                error
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_format() {
        let saved = r#"[{"ip":"10.0.0.1","mask":24,"selected":true},{"ip":"10.0.0.2","mask":8,"subnets":[["Office",50]]}]"#;
        let items: Vec<HistoryItem> = serde_json::from_str(saved).unwrap();
        assert_eq!(
            serde_json::to_string(&items).unwrap(),
            saved.replace(r#","selected":true"#, "")
        );
    }
}
