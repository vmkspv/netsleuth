// history_dialog.rs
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

use std::iter;
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::gettext;
use gtk::glib;

use crate::history::HistoryItem;
use crate::subnet;
use crate::window::NetsleuthWindow;

pub fn present(window: &NetsleuthWindow, planner: bool) {
    let list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list-separate", "history-list"])
        .build();
    let empty_page = adw::StatusPage::builder()
        .icon_name("document-open-recent-symbolic")
        .title(gettext("No History"))
        .description(gettext("Your calculation history will appear here"))
        .build();
    let stack = gtk::Stack::new();
    stack.add_named(&list, Some("history"));
    stack.add_named(&empty_page, Some("empty"));

    let clear_button = gtk::Button::builder()
        .icon_name("user-trash-symbolic")
        .valign(gtk::Align::Center)
        .tooltip_text(gettext("Clear"))
        .css_classes(["flat", "error"])
        .build();
    let header_bar = adw::HeaderBar::new();
    header_bar.pack_start(&clear_button);

    let content_box = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .margin_top(16)
        .margin_bottom(16)
        .margin_start(16)
        .margin_end(16)
        .build();
    content_box.append(&stack);
    let scrolled = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .vexpand(true)
        .child(&content_box)
        .build();
    let toolbar_view = adw::ToolbarView::new();
    toolbar_view.add_top_bar(&header_bar);
    toolbar_view.set_content(Some(&scrolled));
    let toast_overlay = adw::ToastOverlay::new();
    toast_overlay.set_child(Some(&toolbar_view));

    let dialog = adw::Dialog::builder()
        .title(gettext("History"))
        .content_width(350)
        .content_height(400)
        .child(&toast_overlay)
        .build();

    let fill = Rc::new(glib::clone!(
        #[weak]
        window,
        #[weak]
        dialog,
        #[weak]
        list,
        #[weak]
        stack,
        #[weak]
        clear_button,
        move || {
            list.remove_all();
            for item in window.app().history().borrow().items(planner) {
                list.append(&history_row(&window, &dialog, item.clone()));
            }
            let empty = list.first_child().is_none();
            stack.set_visible_child_name(if empty { "empty" } else { "history" });
            clear_button.set_sensitive(!empty);
        }
    ));
    fill();

    clear_button.connect_clicked(glib::clone!(
        #[weak]
        window,
        #[weak]
        toast_overlay,
        move |_| {
            let removed = window.app().history().borrow_mut().clear(planner);
            fill();

            let toast = cleared_toast();
            toast.connect_button_clicked(glib::clone!(
                #[weak]
                window,
                #[strong]
                fill,
                move |_| {
                    window.app().history().borrow_mut().restore(removed.clone());
                    fill();
                }
            ));
            toast_overlay.add_toast(toast);
        }
    ));

    dialog.present(Some(window));
    dialog.grab_focus();
}

// xgettext does not find strings inside `clone!`.
fn cleared_toast() -> adw::Toast {
    adw::Toast::builder()
        .title(gettext("History cleared"))
        .button_label(gettext("Undo"))
        .build()
}

fn history_row(
    window: &NetsleuthWindow,
    dialog: &adw::Dialog,
    item: HistoryItem,
) -> adw::ActionRow {
    let subtitle = match &item.subnets {
        Some(subnets) => {
            let names: Vec<_> = (1..)
                .zip(subnets)
                .map(|(number, (name, _))| subnet::subnet_name(name, number))
                .collect();
            names.join(", ")
        }
        None => subnet::netmask(item.mask).to_string(),
    };
    let row = adw::ActionRow::builder()
        .title(format!("{}/{}", item.ip, item.mask))
        .subtitle(glib::markup_escape_text(&subtitle))
        .subtitle_lines(1)
        .activatable(true)
        .has_tooltip(true)
        .build();
    row.connect_query_tooltip(|row, _, _, _, tooltip| {
        if let Some(label) = subtitle_label(row.upcast_ref())
            && label.layout().is_ellipsized()
        {
            tooltip.set_text(Some(&label.text()));
            true
        } else {
            false
        }
    });
    row.connect_activated(glib::clone!(
        #[weak]
        window,
        #[weak]
        dialog,
        move |_| {
            dialog.close();
            window.show_history_item(&item);
        }
    ));

    let arrow = gtk::Image::from_icon_name("go-next-symbolic");
    arrow.add_css_class("dimmed");
    row.add_suffix(&arrow);
    row
}

fn subtitle_label(widget: &gtk::Widget) -> Option<gtk::Label> {
    if let Some(label) = widget.downcast_ref::<gtk::Label>()
        && label.has_css_class("subtitle")
    {
        return Some(label.clone());
    }
    iter::successors(widget.first_child(), gtk::Widget::next_sibling)
        .find_map(|child| subtitle_label(&child))
}
