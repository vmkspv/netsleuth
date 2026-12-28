// main.rs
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

mod application;
mod cli;
mod history;
mod history_dialog;
mod planner;
mod results;
mod search_provider;
mod subnet;
mod window;

use std::process::ExitCode;

use adw::prelude::*;
use gettextrs::{LocaleCategory, bind_textdomain_codeset, bindtextdomain, setlocale, textdomain};
use gtk::{gio, glib};

use application::NetsleuthApplication;

fn main() -> ExitCode {
    // SAFETY: setlocale is not thread-safe, and no other thread exists yet.
    unsafe { setlocale(LocaleCategory::LcAll, "") };
    let localedir = std::env::var_os("APPDIR").map_or_else(
        || std::path::PathBuf::from(env!("LOCALEDIR")),
        |appdir| std::path::PathBuf::from(appdir).join("usr/share/locale"),
    );
    bindtextdomain("netsleuth", localedir).expect("invalid locale directory");
    bind_textdomain_codeset("netsleuth", "UTF-8").expect("invalid codeset");
    textdomain("netsleuth").expect("invalid text domain");

    if std::env::args_os()
        .nth(1)
        .is_some_and(|argument| argument != "--gapplication-service")
    {
        return cli::run();
    }

    let resource =
        gio::Resource::from_data(&glib::Bytes::from_static(include_bytes!(env!("GRESOURCE"))))
            .expect("invalid embedded resources");
    gio::resources_register(&resource);

    NetsleuthApplication::new().run().into()
}
