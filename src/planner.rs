// planner.rs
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

use adw::prelude::*;
use adw::subclass::prelude::*;
use gettextrs::gettext;
use gtk::glib;

use crate::history::HistoryItem;
use crate::subnet::{self, Field, PlannedSubnet};
use crate::window::{self, NetsleuthWindow};
use crate::{history_dialog, results};

mod imp {
    use super::*;

    #[derive(Default, gtk::CompositeTemplate)]
    #[template(resource = "/io/github/vmkspv/netsleuth/planner.ui")]
    pub struct NetsleuthPlanner {
        #[template_child]
        pub vlsm_ip_entry: TemplateChild<adw::EntryRow>,
        #[template_child]
        pub vlsm_mask_dropdown: TemplateChild<adw::ComboRow>,
        #[template_child]
        pub vlsm_subnets_box: TemplateChild<gtk::ListBox>,
        #[template_child]
        pub vlsm_calculate_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub vlsm_results_group: TemplateChild<adw::PreferencesGroup>,
        #[template_child]
        pub vlsm_results_box: TemplateChild<gtk::ListBox>,

        pub subnet_rows: RefCell<Vec<SubnetRow>>,
        pub plan: RefCell<Vec<PlannedSubnet>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for NetsleuthPlanner {
        const NAME: &'static str = "NetsleuthPlanner";
        type Type = super::NetsleuthPlanner;
        type ParentType = adw::NavigationPage;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
            klass.bind_template_callbacks();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for NetsleuthPlanner {
        fn constructed(&self) {
            self.parent_constructed();
            window::setup_mask_dropdown(&self.vlsm_mask_dropdown, &self.vlsm_ip_entry);
            self.vlsm_calculate_button.set_sensitive(false);
        }
    }

    impl WidgetImpl for NetsleuthPlanner {}
    impl NavigationPageImpl for NetsleuthPlanner {}

    #[gtk::template_callbacks]
    impl NetsleuthPlanner {
        #[template_callback]
        fn on_ip_entry_changed(&self) {
            window::clean_up_ip_later(
                &self.vlsm_ip_entry,
                &self.vlsm_mask_dropdown,
                &self.vlsm_calculate_button,
            );
        }

        #[template_callback]
        fn on_ip_entry_activate(&self) {
            self.obj().calculate();
        }

        #[template_callback]
        fn on_history_button_clicked(&self) {
            history_dialog::present(&self.obj().window(), true);
        }

        #[template_callback]
        fn on_vlsm_mask_changed(&self) {
            self.obj().limit_hosts();
        }

        #[template_callback]
        fn on_add_subnet_clicked(&self) {
            self.obj().add_subnet();
        }

        #[template_callback]
        fn on_vlsm_calculate_clicked(&self) {
            self.obj().calculate();
        }

        #[template_callback]
        fn on_vlsm_copy_all_clicked(&self) {
            let text = results::plan_copy_text(&self.plan.borrow());
            self.obj().window().copy(&text);
        }

        #[template_callback]
        fn on_vlsm_export_clicked(&self) {
            let data = results::plan_json(&self.plan.borrow());
            results::export(&self.obj().window(), &data);
        }
    }
}

pub struct SubnetRow {
    name: adw::EntryRow,
    hosts: gtk::SpinButton,
    remove: gtk::Button,
}

glib::wrapper! {
    pub struct NetsleuthPlanner(ObjectSubclass<imp::NetsleuthPlanner>)
        @extends adw::NavigationPage, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl NetsleuthPlanner {
    pub fn reset(&self) {
        let imp = self.imp();
        imp.vlsm_ip_entry.set_text("");
        imp.vlsm_mask_dropdown.set_selected(24);
        self.clear_subnets();
        self.add_subnet();
        imp.vlsm_results_group.set_visible(false);
    }

    pub fn show_plan(&self, ip: &str, mask: u8, subnets: &[(String, u32)]) {
        let imp = self.imp();
        imp.vlsm_ip_entry.set_text(ip);
        imp.vlsm_mask_dropdown.set_selected(mask.into());
        self.clear_subnets();
        for (name, hosts) in subnets {
            self.add_subnet();
            let rows = imp.subnet_rows.borrow();
            let row = rows.last().expect("a row was just added");
            row.name.set_text(name);
            row.hosts.set_value((*hosts).into());
        }
        self.calculate();
    }

    fn window(&self) -> NetsleuthWindow {
        self.root()
            .and_downcast()
            .expect("the planner is a page of the main window")
    }

    fn add_subnet(&self) {
        let imp = self.imp();
        let position = imp.subnet_rows.borrow().len();
        let name = adw::EntryRow::builder()
            .title(subnet::subnet_name("", position + 1))
            .build();
        let hosts = gtk::SpinButton::builder()
            .adjustment(&gtk::Adjustment::new(1.0, 1.0, 1.0, 1.0, 0.0, 0.0))
            .numeric(true)
            .width_chars(6)
            .valign(gtk::Align::Center)
            .tooltip_text(Field::RequiredHosts.label())
            .build();
        let remove = gtk::Button::builder()
            .icon_name("list-remove-symbolic")
            .valign(gtk::Align::Center)
            .tooltip_text(gettext("Remove"))
            .build();
        remove.add_css_class("flat");
        remove.connect_clicked(glib::clone!(
            #[weak(rename_to = planner)]
            self,
            #[weak]
            name,
            move |_| planner.remove_subnet(&name)
        ));
        name.add_suffix(&hosts);
        name.add_suffix(&remove);

        remove.set_sensitive(position > 0);
        if let Some(first) = imp.subnet_rows.borrow().first() {
            first.remove.set_sensitive(true);
        }
        imp.vlsm_subnets_box.insert(&name, position as i32);
        imp.subnet_rows.borrow_mut().push(SubnetRow {
            name,
            hosts,
            remove,
        });
        self.limit_hosts();
    }

    fn remove_subnet(&self, name: &adw::EntryRow) {
        let imp = self.imp();
        imp.subnet_rows.borrow_mut().retain(|row| row.name != *name);
        imp.vlsm_subnets_box.remove(name);
        let rows = imp.subnet_rows.borrow();
        for (number, row) in (1..).zip(rows.iter()) {
            row.name.set_title(&subnet::subnet_name("", number));
        }
        if let [only] = rows.as_slice() {
            only.remove.set_sensitive(false);
        }
    }

    fn clear_subnets(&self) {
        let imp = self.imp();
        for row in imp.subnet_rows.take() {
            imp.vlsm_subnets_box.remove(&row.name);
        }
    }

    fn limit_hosts(&self) {
        let imp = self.imp();
        let host_bits = 32 - imp.vlsm_mask_dropdown.selected();
        let most = ((1u64 << host_bits).saturating_sub(2)).max(1);
        for row in imp.subnet_rows.borrow().iter() {
            row.hosts.set_range(1.0, most as f64);
        }
    }

    fn calculate(&self) {
        let imp = self.imp();
        let Some((address, ip)) = window::take_address(&imp.vlsm_ip_entry) else {
            return;
        };
        let mask = imp.vlsm_mask_dropdown.selected() as u8;
        let entered: Vec<(String, u32)> = imp
            .subnet_rows
            .borrow()
            .iter()
            .map(|row| {
                row.hosts.update();
                // value_as_int() is too small for a /0 or /1 network.
                (row.name.text().into(), row.hosts.value().round() as u32)
            })
            .collect();
        let named: Vec<_> = (1..)
            .zip(&entered)
            .map(|(number, (name, hosts))| (subnet::subnet_name(name, number), u64::from(*hosts)))
            .collect();

        let window = self.window();
        let plan = match subnet::plan(ip, mask, &named) {
            Ok(plan) => plan,
            Err(error) => {
                imp.vlsm_results_group.set_visible(false);
                window.show_toast(&error.message());
                return;
            }
        };
        window.app().history().borrow_mut().add(HistoryItem {
            ip: address,
            mask,
            subnets: Some(entered),
        });

        imp.vlsm_results_box.remove_all();
        for subnet in &plan {
            let expander = adw::ExpanderRow::builder()
                .title(glib::markup_escape_text(&subnet.name))
                .build();
            for (field, value) in &subnet.rows {
                if *field == Field::Network {
                    expander.set_subtitle(&glib::markup_escape_text(&results::plain(value)));
                }
                expander.add_row(&results::result_row(&window, *field, value, false, false));
            }
            imp.vlsm_results_box.append(&expander);
        }
        imp.plan.replace(plan);
        imp.vlsm_results_group.set_visible(true);
    }
}
