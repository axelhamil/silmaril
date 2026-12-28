//! Lift, gamma, gain and offset of one channel.
//!
//! A port of the `GradingPrimary` of OpenColorIO, video style, with its pivots at 0 and 1:
//! <https://github.com/AcademySoftwareFoundation/OpenColorIO/tree/592a122b37467c3376f2387fbbdbe7b571fad39f/src/OpenColorIO/ops/gradingprimary>.
//! SPDX-License-Identifier: BSD-3-Clause. Copyright Contributors to the OpenColorIO Project, see
//! THIRD_PARTY_NOTICES.md at the root of this crate.

#[derive(Clone, Copy, Debug)]
pub(crate) struct Amounts {
    /// Moves black and leaves white.
    pub lift: f32,
    pub gamma: f32,
    /// Moves white and leaves black.
    pub gain: f32,
    /// Moves everything.
    pub offset: f32,
}

pub(crate) fn curve(amounts: Amounts) -> impl Fn(f32) -> f32 {
    let Amounts { lift, gamma, gain, offset } = amounts;
    let slope = 1.0 / (1.0 / gain + lift);
    let power = 1.0 / gamma;

    move |light| {
        let level = (light + offset + lift) * slope;
        level.abs().powf(power).copysign(level)
    }
}
