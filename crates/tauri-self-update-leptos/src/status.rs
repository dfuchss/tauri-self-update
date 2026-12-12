//! The updater's status as a Leptos context, and the commands the UI sends.

use std::cell::Cell;

use leptos::prelude::*;
use serde::Serialize;
use tauri_self_update_protocol::{
    EVENT_STATUS, INVOKE_COMMAND, INVOKE_GET_STATUS, UpdateCommand, UpdateStatus,
};

use crate::bridge;

/// The updater's status, provided as context.
#[derive(Clone, Copy)]
struct StatusContext(ReadSignal<Option<UpdateStatus>>);

thread_local! {
    /// Set by [`provide_offline_update_status`]: the page talks to no backend.
    static OFFLINE: Cell<bool> = const { Cell::new(false) };
}

/// Provides the updater's status to this component and its children; call it once, near the
/// root, in a window that has the updater plugin. The status is `None` until the backend has
/// answered, and stays `None` when the app has no updater (it could not start). Outside Tauri
/// (the page in a plain browser) it is the default status and commands do nothing.
pub fn provide_update_status() {
    let (status, set_status) = signal(None);
    provide_context(StatusContext(status));
    connect(set_status);
}

/// Like [`provide_update_status`], but never talks to the backend, even inside a Tauri window:
/// the status is the default one and [`send`] does nothing. For demo pages that the app shows
/// in a real window.
pub fn provide_offline_update_status() {
    OFFLINE.set(true);
    let (status, _) = signal(Some(UpdateStatus::default()));
    provide_context(StatusContext(status));
}

/// Whether the page may talk to the updater plugin.
fn connected() -> bool {
    !OFFLINE.get() && bridge::available()
}

/// The status provided by [`provide_update_status`] or [`provide_offline_update_status`].
///
/// # Panics
///
/// If no ancestor component provided the status.
#[must_use]
pub fn use_update_status() -> ReadSignal<Option<UpdateStatus>> {
    expect_context::<StatusContext>().0
}

/// Loads the status from the backend and keeps it current.
fn connect(set_status: WriteSignal<Option<UpdateStatus>>) {
    if !connected() {
        set_status.set(Some(UpdateStatus::default()));
        return;
    }
    bridge::listen(EVENT_STATUS, move |status| set_status.set(Some(status)));
    leptos::task::spawn_local(async move {
        if let Some(status) = bridge::invoke_logged::<Option<UpdateStatus>>(INVOKE_GET_STATUS, ())
            .await
            .flatten()
        {
            set_status.set(Some(status));
        }
    });
}

/// Sends `command` to the updater; the new status arrives through [`use_update_status`].
/// Errors are logged to the console.
pub fn send(command: UpdateCommand) {
    #[derive(Serialize)]
    struct Arguments {
        command: UpdateCommand,
    }
    if connected() {
        leptos::task::spawn_local(async move {
            let _ = bridge::invoke_logged::<()>(INVOKE_COMMAND, Arguments { command }).await;
        });
    }
}
