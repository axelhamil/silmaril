//! What RTX Video needs before it can be chosen: the package of NVIDIA, once the user agrees to its licence.

use egui::{Label, OpenUrl, Ui};

use super::{
    kit::{
        button::{Button, Variant},
        meter::meter,
        tooltip::WithTooltip,
    },
    state::{Installation, Intent, PanelState},
    theme,
};
use crate::{
    application::package_offer::{LICENSE_NOTICE, PackageOffer, megabytes},
    domain::machine::rtx_video::RtxVideoPackage,
};

/// Under the line of RTX Video in the status card.
pub fn show(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let Some(offer) = state.rtx_video_offer.filter(|_| state.machine.rtx_video == RtxVideoPackage::Missing) else {
        return;
    };

    match state.rtx_video_install {
        Installation::Idle | Installation::Failed(_) => {}
        Installation::Asking => ask(ui, &offer, state, intents),
        Installation::Downloading(received) => {
            meter(ui, received as f32 / offer.download_bytes as f32, 0.0);
        }
    }
}

pub fn progress(offer: Option<&PackageOffer>, received: u64) -> String {
    match offer {
        Some(offer) if received < offer.download_bytes => {
            format!("Downloading: {} of {} MB.", megabytes(received), megabytes(offer.download_bytes))
        }
        _ => "Checking and unpacking.".to_owned(),
    }
}

fn ask(ui: &mut Ui, offer: &PackageOffer, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let size = format!(
        "{} MB to download from NVIDIA, {} MB on disk.",
        megabytes(offer.download_bytes),
        megabytes(offer.disk_bytes)
    );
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
