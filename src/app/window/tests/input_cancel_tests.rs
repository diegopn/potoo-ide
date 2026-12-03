use super::super::input_cancel_controller;
use gtk::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

#[test]
#[ignore = "requires a GTK display; run with xvfb-run"]
fn escape_clears_pending_input_and_requests_cancellation() {
    gtk::init().expect("GTK should initialize under Xvfb");
    let entry = gtk::Entry::new();
    entry.set_text("entrada não enviada");
    let cancel_count = Rc::new(Cell::new(0));
    let cancel_count_for_callback = cancel_count.clone();
    let controller = input_cancel_controller(&entry, move || {
        cancel_count_for_callback.set(cancel_count_for_callback.get() + 1);
    });
    entry.add_controller(controller.clone());

    let normal_key = controller.emit_by_name::<bool>(
        "key-pressed",
        &[&gtk::gdk::Key::a, &0_u32, &gtk::gdk::ModifierType::empty()],
    );
    assert!(!normal_key);
    assert_eq!(entry.text(), "entrada não enviada");
    assert_eq!(cancel_count.get(), 0);

    let escape_key = controller.emit_by_name::<bool>(
        "key-pressed",
        &[
            &gtk::gdk::Key::Escape,
            &0_u32,
            &gtk::gdk::ModifierType::empty(),
        ],
    );
    assert!(escape_key);
    assert_eq!(entry.text(), "");
    assert_eq!(cancel_count.get(), 1);
}
