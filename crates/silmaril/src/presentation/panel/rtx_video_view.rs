//! What RTX Video needs before it can be chosen: the package of NVIDIA, once the user agrees to its licence.

use egui::{Label, OpenUrl, Ui};

use super::{
    kit::{
        button::{Button, Variant},
        meter::meter,
        tooltip::WithTooltip,
    },
    state::{Installation, Intent, PanelState},
    theme::{self, Weight},
};
use crate::{
    application::package_offer::{LICENSE_NOTICE, PackageOffer, megabytes},
    domain::machine::RtxVideoPackage,
};

pub fn show(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    if let Some(problem) = state.rtx_video_problem() {
        let text = format!("FSR 1 stands in for RTX Video: {problem}.");
        ui.add(Label::new(theme::text(text, theme::XS, Weight::Medium)).wrap());
    }
    let Some(offer) = state.rtx_video_offer.filter(|_| state.machine.rtx_video == RtxVideoPackage::Missing) else {
        return;
    };

    match state.rtx_video_install {
        Installation::Idle => invite(ui, state),
        Installation::Asking => ask(ui, &offer, state, intents),
        Installation::Downloading(received) => progress(ui, &offer, received),
    }
}

fn invite(ui: &mut Ui, state: &mut PanelState) {
    let help = "Shows the licence of NVIDIA first. Nothing is downloaded before you agree to it.";
    if Button::new("Install RTX Video", Variant::Outline).small().show(ui).tooltip(help).clicked() {
        state.rtx_video_install = Installation::Asking;
    }
}

fn ask(ui: &mut Ui, offer: &PackageOffer, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let size = format!(
        "{} MB to download from NVIDIA, {} MB on disk.",
        megabytes(offer.download_bytes),
        megabytes(offer.disk_bytes)
    );
    ui.label(theme::text("Install RTX Video", theme::XS, Weight::Semibold));
    ui.add(Label::new(theme::muted(LICENSE_NOTICE)).wrap());
    ui.add(Label::new(theme::muted(size)).wrap());

    ui.horizontal_wrapped(|ui| {
        for (index, url) in offer.license_urls.iter().enumerate() {
            let label = if index == 0 { "Read the licence".to_owned() } else { "Read its product terms".to_owned() };
            if Button::new(&label, Variant::Outline).small().show(ui).tooltip(*url).clicked() {
                ui.ctx().open_url(OpenUrl::new_tab(url));
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        let agree = Button::new("I agree, download", Variant::Default).small().show(ui);
        if agree.tooltip("You agree to the licence of NVIDIA. The download starts.").clicked() {
            intents.push(Intent::InstallRtxVideo);
        }
        let cancel = Button::new("Do not install", Variant::Ghost).small().show(ui);
        if cancel.tooltip("Nothing is downloaded. FSR 1 goes on.").clicked() {
            state.rtx_video_install = Installation::Idle;
        }
    });
}

fn progress(ui: &mut Ui, offer: &PackageOffer, received: u64) {
    let text = if received < offer.download_bytes {
        format!("Downloading: {} of {} MB.", megabytes(received), megabytes(offer.download_bytes))
    } else {
        "Checking and unpacking.".to_owned()
    };

    ui.label(theme::text(text, theme::XS, Weight::Medium));
    meter(ui, received as f32 / offer.download_bytes as f32, 0.0);
}
