//! The updater's status as a Leptos context, and the commands the UI sends.

use leptos::prelude::*;
use serde::Serialize;
use tauri_self_update_protocol::{
    EVENT_STATUS, INVOKE_COMMAND, INVOKE_GET_STATUS, UpdateCommand, UpdateStatus,
};

use crate::bridge;

/// The updater's status, provided as context.
#[derive(Clone, Copy)]
struct StatusContext(ReadSignal<Option<UpdateStatus>>);

/// Provides the updater's status to this component and its children; call it once, near the
/// root, in a window that has the updater plugin. The status is `None` until the backend has
/// answered, and stays `None` when the app has no updater (it could not start). Outside Tauri
/// (the page in a plain browser) it is the default status and commands do nothing.
pub fn provide_update_status() {
    let (status, set_status) = signal(None);
    provide_context(StatusContext(status));
    connect(set_status);
}

/// The status provided by [`provide_update_status`].
///
/// # Panics
///
/// If no ancestor component called [`provide_update_status`].
#[must_use]
pub fn use_update_status() -> ReadSignal<Option<UpdateStatus>> {
    expect_context::<StatusContext>().0
}

/// Loads the status from the backend and keeps it current.
fn connect(set_status: WriteSignal<Option<UpdateStatus>>) {
    if !bridge::available() {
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
    if bridge::available() {
        leptos::task::spawn_local(async move {
            let _ = bridge::invoke_logged::<()>(INVOKE_COMMAND, Arguments { command }).await;
        });
    }
}
