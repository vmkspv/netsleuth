// window.rs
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

use std::cell::RefCell;
use std::net::Ipv4Addr;
use std::time::Duration;

use adw::prelude::*;
use adw::subclass::prelude::*;
use gettextrs::gettext;
use gtk::{gio, glib};

use crate::application::NetsleuthApplication;
use crate::history::HistoryItem;
use crate::planner::NetsleuthPlanner;
use crate::subnet::{self, Row};
use crate::{history_dialog, results};

mod imp {
    use super::*;

    #[derive(Default, gtk::CompositeTemplate)]
    #[template(resource = "/io/github/vmkspv/netsleuth/window.ui")]
    pub struct NetsleuthWindow {
        #[template_child]
        pub toast_overlay: TemplateChild<adw::ToastOverlay>,
        #[template_child]
        pub navigation_view: TemplateChild<adw::NavigationView>,
        #[template_child]
        pub split_view: TemplateChild<adw::NavigationSplitView>,
        #[template_child]
        pub ip_entry: TemplateChild<adw::EntryRow>,
        #[template_child]
        pub mask_dropdown: TemplateChild<adw::ComboRow>,
        #[template_child]
        pub show_binary_switch: TemplateChild<adw::SwitchRow>,
        #[template_child]
        pub show_hex_switch: TemplateChild<adw::SwitchRow>,
        #[template_child]
        pub calculate_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub fact_of_the_day_box: TemplateChild<adw::PreferencesGroup>,
        #[template_child]
        pub fact_row: TemplateChild<adw::ActionRow>,
        #[template_child]
        pub sidebar_box: TemplateChild<gtk::Box>,
        #[template_child]
        pub results_pane_box: TemplateChild<gtk::Box>,
        #[template_child]
        pub results_stack: TemplateChild<gtk::Stack>,
        #[template_child]
        pub results_group: TemplateChild<adw::PreferencesGroup>,
        #[template_child]
        pub results_box: TemplateChild<gtk::ListBox>,
        #[template_child]
        pub planner: TemplateChild<NetsleuthPlanner>,

        pub rows: RefCell<Vec<Row>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for NetsleuthWindow {
        const NAME: &'static str = "NetsleuthWindow";
        type Type = super::NetsleuthWindow;
        type ParentType = adw::ApplicationWindow;

        fn class_init(klass: &mut Self::Class) {
            NetsleuthPlanner::ensure_type();
            klass.bind_template();
            klass.bind_template_callbacks();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for NetsleuthWindow {
        fn constructed(&self) {
            self.parent_constructed();
            setup_mask_dropdown(&self.mask_dropdown, &self.ip_entry);
            self.calculate_button.set_sensitive(false);
            self.obj().show_fact_of_the_day();
        }
    }

    impl WidgetImpl for NetsleuthWindow {}
    impl WindowImpl for NetsleuthWindow {}
    impl ApplicationWindowImpl for NetsleuthWindow {}
    impl AdwApplicationWindowImpl for NetsleuthWindow {}

    #[gtk::template_callbacks]
    impl NetsleuthWindow {
        #[template_callback]
        fn on_calculate_clicked(&self) {
            self.obj().calculate();
        }

        #[template_callback]
        fn on_show_binary_changed(&self) {
            self.obj().redraw_results();
        }

        #[template_callback]
        fn on_show_hex_changed(&self) {
            self.obj().redraw_results();
        }

        #[template_callback]
        fn on_ip_entry_changed(&self) {
            clean_up_ip_later(&self.ip_entry, &self.mask_dropdown, &self.calculate_button);
        }

        #[template_callback]
        fn on_ip_entry_activate(&self) {
            self.obj().calculate();
        }

        #[template_callback]
        fn on_history_button_clicked(&self) {
            history_dialog::present(&self.obj(), false);
        }

        #[template_callback]
        fn on_copy_all_clicked(&self) {
            let window = self.obj();
            let (binary, hex) = window.shown_representations();
            window.copy(&results::copy_text(&self.rows.borrow(), binary, hex));
        }

        #[template_callback]
        fn on_export_clicked(&self) {
            let window = self.obj();
            let (binary, hex) = window.shown_representations();
            let data = results::json_object(&self.rows.borrow(), binary, hex);
            results::export(&window, &data.into());
        }

        #[template_callback]
        fn on_subnet_planner_activated(&self) {
            self.planner.reset();
            self.navigation_view.push_by_tag("vlsm");
        }

        #[template_callback]
        fn on_split_view_state_changed(&self) {
            if !self.rows.borrow().is_empty() {
                self.obj().update_results_layout();
            }
        }
    }
}

glib::wrapper! {
    pub struct NetsleuthWindow(ObjectSubclass<imp::NetsleuthWindow>)
        @extends adw::ApplicationWindow, gtk::ApplicationWindow, gtk::Window, gtk::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk::Accessible, gtk::Buildable,
            gtk::ConstraintTarget, gtk::Native, gtk::Root, gtk::ShortcutManager;
}

impl NetsleuthWindow {
    pub fn new(app: &NetsleuthApplication) -> Self {
        glib::Object::builder().property("application", app).build()
    }

    pub fn app(&self) -> NetsleuthApplication {
        self.application()
            .and_downcast()
            .expect("the window belongs to the application")
    }

    pub fn show_toast(&self, message: &str) {
        let toast = adw::Toast::builder()
            .title(message)
            .use_markup(false)
            .timeout(2)
            .build();
        self.add_toast(toast);
    }

    pub fn add_toast(&self, toast: adw::Toast) {
        self.imp().toast_overlay.add_toast(toast);
    }

    pub fn copy(&self, text: &str) {
        self.clipboard().set_text(text);
        self.show_toast(&gettext("Copied to clipboard"));
    }

    pub fn show_history_item(&self, item: &HistoryItem) {
        let imp = self.imp();
        match &item.subnets {
            Some(subnets) => imp.planner.show_plan(&item.ip, item.mask, subnets),
            None => {
                imp.ip_entry.set_text(&item.ip);
                imp.mask_dropdown.set_selected(item.mask.into());
                self.calculate();
            }
        }
        let message = gettext("Calculated: {ip}/{mask}")
            .replace("{ip}", &item.ip)
            .replace("{mask}", &item.mask.to_string());
        self.show_toast(&message);
    }

    fn show_fact_of_the_day(&self) {
        let facts = [
            gettext(
                "The 0.0.0.0 address is used to represent the default route or an unknown target network.",
            ),
            gettext(
                "A PTR record enables reverse DNS lookup, translating an IP address back to a domain name.",
            ),
            gettext(
                "The 240.0.0.0/4 block was originally reserved for future experiments, but is now considered legacy.",
            ),
            gettext(
                "In a /30 subnet, there are only 2 usable IP addresses, often used for point-to-point links.",
            ),
            gettext(
                "Wildcard mask inverts subnet masks, providing flexible IP filtering in access lists.",
            ),
            gettext(
                "An IP's binary representation always has 32 bits, regardless of the decimal notation used.",
            ),
        ];
        let index = glib::random_int_range(0, facts.len() as i32);
        self.imp()
            .fact_row
            .set_subtitle(&glib::markup_escape_text(&facts[index as usize]));
    }

    fn calculate(&self) {
        let imp = self.imp();
        let Some((address, ip)) = take_address(&imp.ip_entry) else {
            return;
        };
        let mask = imp.mask_dropdown.selected() as u8;

        self.app().history().borrow_mut().add(HistoryItem {
            ip: address,
            mask,
            subnets: None,
        });
        imp.rows.replace(subnet::calculate(ip, mask));
        imp.fact_of_the_day_box.set_visible(false);
        self.update_results_layout();
        self.display_results();
    }

    fn shown_representations(&self) -> (bool, bool) {
        let imp = self.imp();
        (
            imp.show_binary_switch.is_active(),
            imp.show_hex_switch.is_active(),
        )
    }

    fn redraw_results(&self) {
        if !self.imp().rows.borrow().is_empty() {
            self.display_results();
        }
    }

    fn display_results(&self) {
        let imp = self.imp();
        let (binary, hex) = self.shown_representations();
        imp.results_stack.set_visible_child_name("results");

        imp.results_box.remove_all();
        for (field, value) in imp.rows.borrow().iter() {
            imp.results_box
                .append(&results::result_row(self, *field, value, binary, hex));
        }

        let group = &imp.results_group;
        group.set_opacity(0.0);
        let target = adw::PropertyAnimationTarget::new(&**group, "opacity");
        let animation = adw::TimedAnimation::new(&**group, 0.0, 1.0, 350, target);
        animation.set_easing(adw::Easing::EaseOutCubic);
        animation.play();
    }

    fn update_results_layout(&self) {
        let imp = self.imp();
        let parent = if imp.split_view.is_collapsed() {
            &*imp.sidebar_box
        } else {
            &*imp.results_pane_box
        };
        let group = imp.results_group.get();
        if let Some(old) = group.parent().and_downcast::<gtk::Box>()
            && old != *parent
        {
            old.remove(&group);
            parent.append(&group);
        }
    }
}

pub fn setup_mask_dropdown(dropdown: &adw::ComboRow, entry: &adw::EntryRow) {
    let masks: gtk::StringList = (0..=32)
        .map(|prefix| format!("{prefix} - {}", subnet::netmask(prefix)))
        .collect();
    dropdown.set_model(Some(&masks));
    dropdown.set_selected(24);
    dropdown.set_expression(Some(gtk::PropertyExpression::new(
        gtk::StringObject::static_type(),
        gtk::Expression::NONE,
        "string",
    )));
    dropdown.connect_selected_notify(glib::clone!(
        #[weak]
        entry,
        move |dropdown| {
            let text = entry.text();
            if let Some((address, prefix)) = text.split_once('/')
                && prefix.parse() != Ok(dropdown.selected())
            {
                entry.set_text(address);
            }
        }
    ));
}

fn without_prefix(text: &str) -> &str {
    text.split_once('/').map_or(text, |(address, _)| address)
}

pub fn take_address(entry: &adw::EntryRow) -> Option<(String, Ipv4Addr)> {
    let text = entry.text();
    let address = without_prefix(&text);
    let ip = address.parse().ok()?;
    if address != text {
        entry.set_text(address);
    }
    Some((address.into(), ip))
}

// An entry cannot be rewritten from inside its own `changed` signal.
pub fn clean_up_ip_later(entry: &adw::EntryRow, dropdown: &adw::ComboRow, button: &gtk::Button) {
    glib::timeout_add_local_once(
        Duration::ZERO,
        glib::clone!(
            #[weak]
            entry,
            #[weak]
            dropdown,
            #[weak]
            button,
            move || {
                let text = entry.text();
                let clean = subnet::validate_ip_input(&text);
                if clean != text {
                    let after = text.chars().count() as i32 - entry.position();
                    entry.set_text(&clean);
                    entry.set_position((clean.chars().count() as i32 - after).max(0));
                }
                if let Some((_, prefix)) = clean.split_once('/')
                    && let Ok(prefix) = prefix.parse()
                {
                    dropdown.set_selected(prefix);
                }
                button.set_sensitive(without_prefix(&clean).parse::<Ipv4Addr>().is_ok());
            }
        ),
    );
}
