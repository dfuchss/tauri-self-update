//! The ready-made updates section.

use leptos::prelude::*;
use tauri_self_update_protocol::{UpdateCommand, UpdateState, UpdateStatus};

use crate::labels::Labels;
use crate::status::{send, use_update_status};

/// The updates section: the state, the buttons, the switch for automatic checks (unless the app
/// checks by hand only) and notes.
/// Renders nothing while the status is unknown or when the app has no updater. It needs
/// [`crate::provide_update_status`] above it.
///
/// Styling hooks (stable class names): `updates-title`, `form`, `frow` (with `toggle`),
/// `flabel`, `fctl`, `hint`, `switch`, `update-state` (with `ready`), `update-actions`, `btn`
/// (with `primary`), `note` (with `error`).
#[component]
#[expect(
    clippy::must_use_candidate,
    reason = "the component macro generates the function; it cannot be annotated"
)]
pub fn UpdatesSection(
    /// The texts; default: English, for an app called "The app".
    #[prop(optional)]
    labels: Labels,
) -> impl IntoView {
    let status = use_update_status();
    let labels = StoredValue::new(labels);
    view! {
        <Show when=move || status.with(Option::is_some)>
            <Details labels=labels.get_value() />
        </Show>
    }
}

#[component]
fn Details(labels: Labels) -> impl IntoView {
    let status = Signal::derive({
        let status = use_update_status();
        move || status.get().unwrap_or_default()
    });
    let state = Memo::new(move |_| status.with(|status| status.state.clone()));
    let ready = move || matches!(state.get(), UpdateState::Ready { .. });
    let busy = move || {
        matches!(
            state.get(),
            UpdateState::Checking | UpdateState::Downloading { .. }
        )
    };
    let has_update = move || status.with(UpdateStatus::has_update);
    let auto_check = Signal::derive(move || status.with(|status| status.auto_check));
    let manual_reason = move || status.with(|status| status.manual_reason.clone());
    let relaunches = move || status.with(|status| status.relaunches);
    let offers_auto_check = move || status.with(|status| !status.manual_checks_only);
    let last_failure = move || status.with(|status| status.last_failure.clone());
    let labels = StoredValue::new(labels);
    let text = move |pick: &dyn Fn(&Labels) -> String| labels.with_value(pick);
    view! {
        <h2 class="updates-title">{move || text(&|labels| labels.title.clone())}</h2>
        <div class="form">
            <Row label=move || text(&|labels| labels.status.clone())>
                <span class="update-state" class:ready=ready>
                    {move || labels.with_value(|labels| state_text(labels, &state.get()))}
                </span>
            </Row>
            <Row label=String::new>
                <div class="update-actions">
                    <Show when=ready>
                        <button class="btn primary" on:click=move |_| send(UpdateCommand::ApplyUpdate)>
                            {move || text(&|labels| apply_label(labels, relaunches()))}
                        </button>
                    </Show>
                    <button class="btn" disabled=busy on:click=move |_| send(UpdateCommand::CheckNow)>
                        {move || text(&|labels| labels.check_now.clone())}
                    </button>
                    <Show when=has_update>
                        <button class="btn" on:click=move |_| send(UpdateCommand::OpenReleasePage)>
                            {move || text(&|labels| labels.release_notes.clone())}
                        </button>
                    </Show>
                </div>
            </Row>
            <Show when=offers_auto_check>
                <label class="frow toggle">
                    <span class="flabel">{move || text(&|labels| labels.auto_check.clone())}</span>
                    <span class="fctl">
                        <input type="checkbox" class="switch"
                            prop:checked=move || auto_check.get()
                            on:change=move |event| send(UpdateCommand::SetAutoCheck { enabled: event_target_checked(&event) }) />
                        <span class="hint">{move || text(&|labels| labels.auto_check_hint.clone())}</span>
                    </span>
                </label>
            </Show>
        </div>
        <Show when=ready>
            <p class="note">{move || text(&|labels| apply_note(labels, relaunches()))}</p>
        </Show>
        {move || manual_reason().map(|reason| view! {
            <p class="note">{labels.with_value(|labels| labels.fill(&labels.manual, &[("reason", &reason)]))}</p>
        })}
        {move || last_failure().map(|failure| view! {
            <div class="note error">
                {labels.with_value(|labels| labels.fill(&labels.last_failure, &[("failure", &failure)]))}
            </div>
        })}
    }
}

/// A labelled row of the form.
#[component]
fn Row(#[prop(into)] label: Signal<String>, children: Children) -> impl IntoView {
    view! {
        <div class="frow">
            <span class="flabel">{move || label.get()}</span>
            <div class="fctl">{children()}</div>
        </div>
    }
}

fn state_text(labels: &Labels, state: &UpdateState) -> String {
    match state {
        UpdateState::Idle => labels.idle.clone(),
        UpdateState::Checking => labels.checking.clone(),
        UpdateState::UpToDate => labels.fill(&labels.up_to_date, &[]),
        UpdateState::Available { version } => {
            labels.fill(&labels.available, &[("version", version)])
        }
        UpdateState::Downloading {
            version,
            percent: Some(percent),
        } => labels.fill(
            &labels.downloading_percent,
            &[("version", version), ("percent", &percent.to_string())],
        ),
        UpdateState::Downloading { version, .. } => {
            labels.fill(&labels.downloading, &[("version", version)])
        }
        UpdateState::Ready { version } => labels.fill(&labels.ready, &[("version", version)]),
        UpdateState::Failed { message } => labels.fill(&labels.failed, &[("message", message)]),
    }
}

/// The button that quits the app and swaps in the staged update.
fn apply_label(labels: &Labels, relaunches: bool) -> String {
    if relaunches {
        labels.restart_and_update.clone()
    } else {
        labels.quit_and_update.clone()
    }
}

/// What the apply button does.
fn apply_note(labels: &Labels, relaunches: bool) -> String {
    let note = if relaunches {
        &labels.restart_note
    } else {
        &labels.quit_note
    };
    labels.fill(note, &[])
}
