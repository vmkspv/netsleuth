// search_provider.rs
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

use std::collections::HashMap;
use std::net::Ipv4Addr;

use adw::prelude::*;
use gtk::{gio, glib};

use crate::application::NetsleuthApplication;
use crate::history::HistoryItem;
use crate::subnet;
use crate::window::NetsleuthWindow;

const INTERFACE: &str = r#"<node><interface name="org.gnome.Shell.SearchProvider2">
<method name="GetInitialResultSet">
  <arg type="as" direction="in"/><arg type="as" direction="out"/></method>
<method name="GetSubsearchResultSet">
  <arg type="as" direction="in"/><arg type="as" direction="in"/><arg type="as" direction="out"/></method>
<method name="GetResultMetas">
  <arg type="as" direction="in"/><arg type="aa{sv}" direction="out"/></method>
<method name="ActivateResult">
  <arg type="s" direction="in"/><arg type="as" direction="in"/><arg type="u" direction="in"/></method>
<method name="LaunchSearch">
  <arg type="as" direction="in"/><arg type="u" direction="in"/></method>
</interface></node>"#;

enum Call {
    Search(Vec<String>),
    Describe(Vec<String>),
    Activate(String),
    Launch(Vec<String>),
}

impl DBusMethodCall for Call {
    fn parse_call(
        _: &str,
        _: Option<&str>,
        method: &str,
        params: glib::Variant,
    ) -> Result<Self, glib::Error> {
        match method {
            "GetInitialResultSet" => params.get().map(|(terms,)| Self::Search(terms)),
            "GetSubsearchResultSet" => params
                .get()
                .map(|(_, terms): (Vec<String>, _)| Self::Search(terms)),
            "GetResultMetas" => params.get().map(|(ids,)| Self::Describe(ids)),
            "ActivateResult" => params
                .get()
                .map(|(id, _, _): (_, Vec<String>, u32)| Self::Activate(id)),
            "LaunchSearch" => params.get().map(|(terms, _): (_, u32)| Self::Launch(terms)),
            _ => None,
        }
        .ok_or_else(|| glib::Error::new(gio::DBusError::UnknownMethod, method))
    }
}

pub fn register(
    app: &NetsleuthApplication,
    connection: &gio::DBusConnection,
    application_path: &str,
) -> Result<gio::RegistrationId, glib::Error> {
    let interface = gio::DBusNodeInfo::for_xml(INTERFACE)
        .expect("valid introspection data")
        .lookup_interface("org.gnome.Shell.SearchProvider2")
        .expect("the interface is described");
    connection
        .register_object(&format!("{application_path}/SearchProvider"), &interface)
        .typed_method_call::<Call>()
        .invoke_and_return(glib::clone!(
            #[weak]
            app,
            #[upgrade_or]
            Ok(None),
            move |_, _, call| Ok(answer(&app, call))
        ))
        .build()
}

fn answer(app: &NetsleuthApplication, call: Call) -> Option<glib::Variant> {
    // Restarts the inactivity timeout between keystrokes.
    let _hold = app.hold();
    match call {
        Call::Search(terms) => {
            let history = app.history().borrow();
            Some((search(&terms, history.items(false)),).to_variant())
        }
        Call::Describe(ids) => {
            let metas: Vec<_> = ids.iter().filter_map(|id| meta(id)).collect();
            Some((metas,).to_variant())
        }
        Call::Activate(id) => {
            if let Some(chosen) = subnet::parse_cidr(&id) {
                open_window(app, Some(chosen));
            }
            None
        }
        Call::Launch(terms) => {
            open_window(app, typed_cidr(&terms));
            None
        }
    }
}

fn typed_cidr(terms: &[String]) -> Option<(Ipv4Addr, u8)> {
    match terms {
        [only] => subnet::parse_cidr(only),
        _ => None,
    }
}

fn search<'a>(terms: &[String], history: impl Iterator<Item = &'a HistoryItem>) -> Vec<String> {
    if terms.iter().all(|term| term.trim().is_empty()) {
        return Vec::new();
    }
    let typed = typed_cidr(terms).map(|(ip, mask)| format!("{ip}/{mask}"));
    let terms: Vec<_> = terms.iter().map(|term| term.to_lowercase()).collect();
    let found = history.filter_map(|item| {
        let id = format!("{}/{}", item.ip, item.mask);
        let netmask = subnet::netmask(item.mask).to_string();
        let matches = terms
            .iter()
            .all(|term| id.contains(term) || netmask.contains(term));
        (matches && typed.as_ref() != Some(&id)).then_some(id)
    });
    typed.clone().into_iter().chain(found).collect()
}

fn meta(id: &str) -> Option<HashMap<&'static str, glib::Variant>> {
    let (_, mask) = subnet::parse_cidr(id)?;
    let icon = gio::ThemedIcon::new("io.github.vmkspv.netsleuth")
        .serialize()
        .expect("themed icons can be serialized");
    Some(HashMap::from([
        ("id", id.to_variant()),
        ("name", id.to_variant()),
        (
            "description",
            subnet::netmask(mask).to_string().to_variant(),
        ),
        ("icon", icon),
    ]))
}

fn open_window(app: &NetsleuthApplication, chosen: Option<(Ipv4Addr, u8)>) {
    let window = NetsleuthWindow::new(app);
    window.present();
    if let Some((ip, mask)) = chosen {
        window.show_history_item(&HistoryItem {
            ip: ip.to_string(),
            mask,
            subnets: None,
        });
    }
}
