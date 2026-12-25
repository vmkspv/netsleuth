// application.rs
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

use std::cell::{OnceCell, RefCell};

use adw::prelude::*;
use adw::subclass::prelude::*;
use gettextrs::gettext;
use gtk::{gio, glib};

use crate::history::History;
use crate::search_provider;
use crate::window::NetsleuthWindow;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct NetsleuthApplication {
        pub history: OnceCell<RefCell<History>>,
        search_provider: RefCell<Option<gio::RegistrationId>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for NetsleuthApplication {
        const NAME: &'static str = "NetsleuthApplication";
        type Type = super::NetsleuthApplication;
        type ParentType = adw::Application;
    }

    impl ObjectImpl for NetsleuthApplication {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().setup_actions();
        }
    }

    impl ApplicationImpl for NetsleuthApplication {
        fn startup(&self) {
            self.parent_startup();
            self.history
                .get_or_init(|| RefCell::new(History::load(History::default_path())));
            let app = self.obj();
            if app.flags().contains(gio::ApplicationFlags::IS_SERVICE) {
                app.set_inactivity_timeout(10_000);
            }
        }

        fn dbus_register(
            &self,
            connection: &gio::DBusConnection,
            object_path: &str,
        ) -> Result<(), glib::Error> {
            self.parent_dbus_register(connection, object_path)?;
            let id = search_provider::register(&self.obj(), connection, object_path)?;
            self.search_provider.replace(Some(id));
            Ok(())
        }

        fn dbus_unregister(&self, connection: &gio::DBusConnection, object_path: &str) {
            if let Some(id) = self.search_provider.take() {
                connection
                    .unregister_object(id)
                    .expect("registered on this connection");
            }
            self.parent_dbus_unregister(connection, object_path);
        }

        fn activate(&self) {
            self.obj().new_window();
        }
    }

    impl GtkApplicationImpl for NetsleuthApplication {}
    impl AdwApplicationImpl for NetsleuthApplication {}
}

glib::wrapper! {
    pub struct NetsleuthApplication(ObjectSubclass<imp::NetsleuthApplication>)
        @extends adw::Application, gtk::Application, gio::Application,
        @implements gio::ActionGroup, gio::ActionMap;
}

impl NetsleuthApplication {
    pub fn new() -> Self {
        glib::Object::builder()
            .property("application-id", "io.github.vmkspv.netsleuth")
            .build()
    }

    pub fn history(&self) -> &RefCell<History> {
        self.imp().history.get().expect("loaded at startup")
    }

    fn setup_actions(&self) {
        let about = gio::ActionEntry::builder("about")
            .activate(|app: &Self, _, _| app.show_about())
            .build();
        let close_window = gio::ActionEntry::builder("close-window")
            .activate(|app: &Self, _, _| {
                if let Some(window) = app.active_window() {
                    window.close();
                }
            })
            .build();
        let new_window = gio::ActionEntry::builder("new-window")
            .activate(|app: &Self, _, _| app.new_window())
            .build();
        let quit = gio::ActionEntry::builder("quit")
            .activate(|app: &Self, _, _| app.quit())
            .build();
        self.add_action_entries([about, close_window, new_window, quit]);

        self.set_accels_for_action("app.close-window", &["<Primary>w"]);
        self.set_accels_for_action("app.new-window", &["<Primary>n"]);
        self.set_accels_for_action("app.quit", &["<Primary>q"]);
    }

    fn new_window(&self) {
        NetsleuthWindow::new(self).present();
    }

    fn show_about(&self) {
        let about = adw::AboutDialog::from_appdata(
            "/io/github/vmkspv/netsleuth/metainfo.xml",
            Some(env!("VERSION")),
        );
        about.set_developers(&["Vladimir Kosolapov https://github.com/vmkspv"]);
        about.set_translator_credits(translator_credits(&glib::language_names()));
        about.set_copyright("© 2024-2026 Vladimir Kosolapov");
        about.add_other_app(
            "io.github.vmkspv.lenspect",
            "Lenspect",
            // Translators: Metainfo and translations for the Lenspect <https://github.com/vmkspv/lenspect>
            &gettext("Scan files for threats"),
        );
        about.present(self.active_window().as_ref());
    }
}

fn translator_credits(languages: &[impl AsRef<str>]) -> &'static str {
    languages
        .iter()
        .find_map(|language| match language.as_ref() {
            "az" => Some("Jamal Kamaladdinoglu https://github.com/jamalkamaladdin"),
            "bg" => Some("twlvnn kraftwerk https://github.com/twlvnn"),
            "es" => Some("Pedro Flores https://github.com/PedroFlores199"),
            "it" => Some("Albano Battistella https://github.com/albanobattistella"),
            "ja" => Some("Ryo Nakano https://github.com/ryonakano"),
            "ka" => Some("Temuri Doghonadze https://github.com/NorwayFun"),
            "pl" => Some("dawkagaming https://github.com/dawkagaming"),
            "pt_BR" => Some(
                "Cristiano Fraga G. Nunes https://github.com/cfgnunes\n\
                 Kelvin Ribeiro Novais https://github.com/KelvinNovais",
            ),
            "ru" | "uk" => Some("Vladimir Kosolapov https://github.com/vmkspv"),
            "tr" => Some("Sabri Ünal https://github.com/yakushabb"),
            _ => None,
        })
        .unwrap_or_default()
}
