use silmaril_settings::{Block, SettingKey, Settings, SizeLimit, StabilityMethod, Step};

use super::SessionStatus;

/// Why moving this setting changes nothing now, though nothing prevents it. `session` is the running overlay, whose
/// video tells more.
pub fn reason(key: SettingKey, settings: &Settings, session: Option<&SessionStatus>) -> Option<String> {
    waits_for(key, settings)
        .map(|need| format!("No effect now: {need}"))
        .or_else(|| makes_no_difference(key, settings, session?))
}

/// The other setting it needs.
fn waits_for(key: SettingKey, settings: &Settings) -> Option<&'static str> {
    use SettingKey as Key;
    let Settings { neural, repeat, detail, wheels, .. } = settings;
    let tells = |is_idle: bool, words| is_idle.then_some(words);
    let is_taa = neural.stability_method == StabilityMethod::Taa;

    if key.definition().step == Step::Neural
        && ![Key::NeuralEnabled, Key::Intensity].contains(&key)
        && neural.intensity == 0.0
    {
        return Some("Intensity is at 0%.");
    }

    match key {
        Key::ComparePosition => tells(!settings.compare.enabled, "Before and after is off."),
        Key::EdgeThreshold => tells(detail.edge_smoothing == 0.0, "Edge smoothing is at 0%."),
        Key::DebandRange => tells(detail.deband == 0.0, "Deband is at 0%."),
        Key::GrainSize | Key::GrainColor => tells(detail.grain == 0.0, "Film grain is at 0%."),
        Key::MotionSearch => tells(neural.stability_method == StabilityMethod::Off, "Stability method is off.")
            .or(tells(is_taa && neural.stability == 0.0, "Stability is at 0%.")),
        Key::StabilityTolerance => tells(is_taa && neural.stability == 0.0, "Stability is at 0%."),
        Key::ChangeChroma => tells(neural.keep_colors == 1.0, "Keep colors is at 100%."),
        Key::RepeatCustom => tells(neural.passes == 1, "there is only 1 pass."),
        Key::RepeatStyle | Key::RepeatLight | Key::RepeatTexture | Key::RepeatSkinTexture => {
            tells(neural.passes == 1, "there is only 1 pass.")
                .or(tells(!repeat.custom, "Settings of their own is off."))
        }
        Key::LutStrength | Key::LutInput => tells(settings.lut.file.is_empty(), "no look file is chosen."),
        Key::WheelShadowsHue => tells(wheels.shadows_saturation == 0.0, "the strength of the shadows is at 0%."),
        Key::WheelMidtonesHue => tells(wheels.midtones_saturation == 0.0, "the strength of the mid tones is at 0%."),
        Key::WheelHighlightsHue => {
            tells(wheels.highlights_saturation == 0.0, "the strength of the highlights is at 0%.")
        }
        Key::WheelGlobalHue => tells(wheels.global_saturation == 0.0, "the strength of the whole picture is at 0%."),
        _ => None,
    }
}

/// The video and the screen give the same picture with other values.
fn makes_no_difference(key: SettingKey, settings: &Settings, session: &SessionStatus) -> Option<String> {
    use SettingKey as Key;
    let lines = |(width, height): (u32, u32)| width.min(height);
    let (source, output) = (lines(session.source), lines(session.output));
    if source == 0 {
        return None;
    }

    match key {
        Key::SourceHeight if settings.source_height.is_automatic() => session
            .video_height
            .map(|found| format!("{found}p was found: choosing {found}p by hand gives the same picture.")),
        Key::SkinTexture if settings.neural.skin_texture == settings.neural.texture => {
            Some("It equals Texture, which skin follows below 0% too: both give the same picture.".to_owned())
        }
        Key::SizeLimit => {
            let is_enlarged_first = settings.order.is_before(Block::Upscale, Block::Neural);
            let given = if is_enlarged_first { output } else { source };
            (given <= SizeLimit::AUTO_LINES).then(|| {
                format!("DLSS 5 gets {given} lines: both choices are the same up to {}.", SizeLimit::AUTO_LINES)
            })
        }
        Key::OutputSize => {
            let wanted = settings.output_size.lines()?;
            (output < wanted).then(|| format!("The video is only shown on {output} lines."))
        }
        Key::Upscaler | Key::RtxVideoQuality if session.source == session.output => {
            Some("The video already has the size it is shown at: nothing is enlarged.".to_owned())
        }
        Key::FrameLimit => {
            let limit = settings.frame_limit?;
            // A rate is measured, never exact.
            let is_under = session.fps >= 1.0 && session.fps < limit as f32 * 0.9;
            is_under.then(|| format!("Only {:.0} frames come per second.", session.fps))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use silmaril_settings::{Order, OutputSize, SourceHeight};

    use super::*;

    fn session() -> SessionStatus {
        SessionStatus { source: (1920, 1080), output: (3840, 2160), fps: 24.0, ..SessionStatus::default() }
    }

    fn told(key: SettingKey, settings: &Settings, session: &SessionStatus) -> bool {
        reason(key, settings, Some(session)).is_some()
    }

    /// Each setting where it changes nothing, then the nearest case where it does.
    #[test]
    fn a_setting_that_gives_the_same_picture_says_so() {
        use SettingKey as Key;
        let plain = Settings::default();
        let enlarged_first =
            Settings { order: Order::repaired([Block::Upscale, Block::Neural]), ..Settings::default() };
        let limited = |limit| Settings { frame_limit: Some(limit), ..Settings::default() };
        let output = Settings { output_size: OutputSize::Lines1440, ..Settings::default() };
        let by_hand = Settings { source_height: SourceHeight::Lines(720), ..Settings::default() };
        let mut same_skin = Settings::default();
        same_skin.neural.skin_texture = same_skin.neural.texture;

        let larger = SessionStatus { source: (2560, 1440), ..session() };
        let paused = SessionStatus { fps: 0.0, ..session() };
        let small = SessionStatus { output: (1920, 1080), ..session() };
        let exact = SessionStatus { output: (2560, 1440), ..session() };
        let found = SessionStatus { video_height: Some(1080), ..session() };

        for (key, settings, session) in [
            (Key::SizeLimit, &plain, session()),
            (Key::FrameLimit, &limited(60), session()),
            (Key::OutputSize, &output, small.clone()),
            (Key::Upscaler, &output, small),
            (Key::SourceHeight, &plain, found.clone()),
            (Key::SkinTexture, &same_skin, session()),
        ] {
            assert!(told(key, settings, &session), "{}", key.name());
        }
        for (key, settings, session) in [
            (Key::SizeLimit, &plain, larger),
            (Key::SizeLimit, &enlarged_first, session()),
            (Key::FrameLimit, &limited(24), session()),
            (Key::FrameLimit, &limited(60), paused),
            (Key::OutputSize, &output, session()),
            (Key::OutputSize, &output, exact),
            (Key::Upscaler, &output, session()),
            (Key::SourceHeight, &by_hand, found),
            (Key::SkinTexture, &plain, session()),
        ] {
            assert!(!told(key, settings, &session), "{} has an effect", key.name());
        }
        assert!(reason(Key::SizeLimit, &plain, None).is_none(), "the video is not known");
    }
}
