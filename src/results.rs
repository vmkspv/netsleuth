// results.rs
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

use std::net::Ipv4Addr;

use adw::prelude::*;
use gettextrs::gettext;
use gtk::{gio, glib};
use serde_json::{Map, json};

use crate::subnet::{Field, PlannedSubnet, Row, Value};
use crate::window::NetsleuthWindow;

pub fn representations(address: Ipv4Addr, binary: bool, hex: bool) -> Vec<(&'static str, String)> {
    let [a, b, c, d] = address.octets();
    let mut shown = Vec::new();
    if binary {
        shown.push(("binary", format!("{a:08b}.{b:08b}.{c:08b}.{d:08b}")));
    }
    if hex {
        shown.push(("hexadecimal", format!("{a:02X}.{b:02X}.{c:02X}.{d:02X}")));
    }
    shown
}

fn hosts_with_formula(count: u64, prefix: u8) -> String {
    if prefix >= 31 {
        return count.to_string();
    }
    let exponent: String = (32 - prefix)
        .to_string()
        .bytes()
        .map(|digit| ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'][usize::from(digit - b'0')])
        .collect();
    format!("{count} (2{exponent} - 2)")
}

pub fn plain(value: &Value) -> String {
    match value {
        Value::Address(address) => address.to_string(),
        Value::Hosts { count, .. } => count.to_string(),
        Value::Category(category) => category.label(),
        Value::Text(text) => text.clone(),
    }
}

fn row_texts(value: &Value, binary: bool, hex: bool) -> (String, String) {
    match *value {
        Value::Address(address) => {
            let mut markup = address.to_string();
            let mut text = markup.clone();
            for (_, line) in representations(address, binary, hex) {
                markup += &format!("\n<tt>{line}</tt>");
                text += &format!("\n{line}");
            }
            (markup, text)
        }
        Value::Hosts { count, prefix } => {
            let text = hosts_with_formula(count, prefix);
            (text.clone(), text)
        }
        _ => {
            let text = plain(value);
            (glib::markup_escape_text(&text).into(), text)
        }
    }
}

pub fn result_row(
    window: &NetsleuthWindow,
    field: Field,
    value: &Value,
    binary: bool,
    hex: bool,
) -> adw::ActionRow {
    let (subtitle, copied) = row_texts(value, binary, hex);
    let row = adw::ActionRow::builder()
        .title(glib::markup_escape_text(&field.label()))
        .subtitle(subtitle)
        .subtitle_selectable(true)
        .css_classes(["property"])
        .build();
    let copy_button = gtk::Button::builder()
        .icon_name("edit-copy-symbolic")
        .valign(gtk::Align::Center)
        .tooltip_text(gettext("Copy"))
        .build();
    copy_button.add_css_class("flat");
    copy_button.connect_clicked(glib::clone!(
        #[weak]
        window,
        move |_| window.copy(&copied)
    ));
    row.add_suffix(&copy_button);
    row
}

pub fn copy_text(rows: &[Row], binary: bool, hex: bool) -> String {
    let lines: Vec<_> = rows
        .iter()
        .map(|(field, value)| {
            let mut line = format!("{}: {}", field.label(), plain(value));
            if let Value::Address(address) = *value {
                for (_, form) in representations(address, binary, hex) {
                    line += &format!(" ({form})");
                }
            }
            line
        })
        .collect();
    lines.join("\n")
}

pub fn json_object(rows: &[Row], binary: bool, hex: bool) -> Map<String, serde_json::Value> {
    rows.iter()
        .map(|(field, value)| {
            let value = match *value {
                Value::Address(address) if binary || hex => {
                    let mut forms = Map::from_iter([("decimal".into(), plain(value).into())]);
                    for (name, form) in representations(address, binary, hex) {
                        forms.insert(name.into(), form.into());
                    }
                    forms.into()
                }
                Value::Category(category) => json!(category.key()),
                _ => json!(plain(value)),
            };
            (field.key().into(), value)
        })
        .collect()
}

pub fn plan_copy_text(plan: &[PlannedSubnet]) -> String {
    let blocks: Vec<_> = plan
        .iter()
        .map(|subnet| {
            let rows = copy_text(&subnet.rows, false, false);
            format!("{}\n{rows}", subnet.name)
        })
        .collect();
    blocks.join("\n\n")
}

pub fn plan_json(plan: &[PlannedSubnet]) -> serde_json::Value {
    let subnets = plan.iter().map(|subnet| {
        let mut object = Map::from_iter([("Name".into(), subnet.name.as_str().into())]);
        object.extend(json_object(&subnet.rows, false, false));
        serde_json::Value::Object(object)
    });
    subnets.collect()
}

pub fn export(window: &NetsleuthWindow, data: &serde_json::Value) {
    let json = serde_json::to_string_pretty(data).expect("string keys always serialize");

    let filter = gtk::FileFilter::new();
    filter.add_mime_type("application/json");
    let filters = gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    let dialog = gtk::FileDialog::builder()
        .title(gettext("Export results"))
        .initial_name("results.json")
        .default_filter(&filter)
        .filters(&filters)
        .build();

    dialog.save(
        Some(window),
        gio::Cancellable::NONE,
        glib::clone!(
            #[weak]
            window,
            move |chosen| match chosen {
                Ok(file) => write_export(&window, &file, &json),
                Err(error) => show_failure(&window, &error),
            }
        ),
    );
}

fn write_export(window: &NetsleuthWindow, file: &gio::File, json: &str) {
    let written = file.replace_contents(
        json.as_bytes(),
        None,
        false,
        gio::FileCreateFlags::NONE,
        gio::Cancellable::NONE,
    );
    if let Err(error) = written {
        show_failure(window, &error);
        return;
    }

    let name = file.basename().unwrap_or_default();
    let toast = adw::Toast::builder()
        .title(gettext("Saved to {file}").replace("{file}", &name.to_string_lossy()))
        .use_markup(false)
        .button_label(gettext("Open"))
        .build();
    toast.connect_button_clicked(glib::clone!(
        #[weak]
        window,
        #[strong]
        file,
        move |_| {
            gtk::FileLauncher::new(Some(&file)).launch(
                Some(&window),
                gio::Cancellable::NONE,
                glib::clone!(
                    #[weak]
                    window,
                    move |launched| {
                        if let Err(error) = launched {
                            show_failure(&window, &error);
                        }
                    }
                ),
            );
        }
    ));
    window.add_toast(toast);
}

fn show_failure(window: &NetsleuthWindow, error: &glib::Error) {
    if !error.matches(gtk::DialogError::Dismissed) {
        window.show_toast(error.message());
    }
}
