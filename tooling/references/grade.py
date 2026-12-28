"""Writes what the original implementations of the grade give, for the tests of `modules/render/src/domain/grade`.

    pip install opencolorio==2.5.0 colour-science scipy numpy
    python tooling/references/grade.py modules/render/tests/references
"""

import sys
from pathlib import Path

import colour
import numpy as np
import PyOpenColorIO as ocio
from scipy.interpolate import PchipInterpolator

LIGHTS = np.linspace(0, 1, 21)
VIDEO = ocio.GRADING_VIDEO


def run(transform, colors):
    config = ocio.Config.CreateRaw()
    processor = config.getProcessor(transform).getDefaultCPUProcessor()
    pixels = np.asarray(colors, dtype=np.float32).copy()
    processor.applyRGB(pixels)
    return pixels


def grays(transform):
    return run(transform, np.repeat(LIGHTS[:, None], 3, axis=1))[:, 0]


def numbers(values):
    return " ".join(f"{value:.6f}" for value in np.ravel(values))


def tone():
    parts = ["highlights", "whites", "shadows", "blacks", "s_contrast"]
    neutral = [1.0] * len(parts)
    cases = [
        [amount if index == part else 1.0 for index in range(len(parts))]
        for part in range(len(parts))
        for amount in (0.2, 0.7, 1.3, 1.8)
    ]
    cases += [neutral, [0.6, 1.5, 1.6, 0.5, 1.7], [1.7, 0.4, 0.3, 1.6, 0.2]]
    for case in cases:
        value = ocio.GradingTone(VIDEO)
        for part, amount in zip(parts, case):
            if part == "s_contrast":
                value.scontrast = amount
                continue
            zone = getattr(value, part)
            zone.master = amount
            setattr(value, part, zone)
        yield f"{numbers(case)} : {numbers(grays(ocio.GradingToneTransform(value, VIDEO, False)))}"


def primary():
    for lift, gamma, gain, offset in [(0.1, 1, 1, 0), (0, 1.5, 1, 0), (0, 1, 0.7, 0), (0, 1, 1, -0.1), (-0.05, 0.6, 1.4, 0.08)]:
        value = ocio.GradingPrimary(VIDEO)
        value.lift, value.gamma, value.gain, value.offset = (
            ocio.GradingRGBM(0, 0, 0, amount) if is_sum else ocio.GradingRGBM(1, 1, 1, amount)
            for amount, is_sum in [(lift, True), (gamma, False), (gain, False), (offset, True)]
        )
        result = np.clip(grays(ocio.GradingPrimaryTransform(value, VIDEO, False)), 0, 1)
        yield f"{numbers([lift, gamma, gain, offset])} : {numbers(result)}"


def pchip():
    for points in [
        [[0, 0], [0.25, 0.4], [0.5, 0.45], [1, 1]],
        [[0, 0.1], [0.3, 0.6], [0.6, 0.6], [1, 0.9]],
        [[0, 0], [0.1, 0.5], [0.9, 0.55], [1, 0]],
        [[0, 0.2], [1, 0.8]],
    ]:
        x, y = np.transpose(points)
        yield f"{numbers(points)} : {numbers(PchipInterpolator(x, y)(LIGHTS))}"


def white_balance():
    """Bradford from D65 to a white of the CIE daylight locus, on linear Rec. 709 colors."""
    space = colour.RGB_COLOURSPACES["sRGB"]
    d65 = colour.xy_to_XYZ(space.whitepoint)
    for mired in (-60, -20, 20, 45, 80):
        # The correlated color temperature of D65, whose name predates the second radiation constant of today.
        kelvin = 1e6 / (1e6 / 6504 + mired)
        white = colour.xy_to_XYZ(colour.temperature.CCT_to_xy_CIE_D(kelvin))
        adapt = colour.adaptation.matrix_chromatic_adaptation_VonKries(d65, white, transform="Bradford")
        to_xyz = colour.normalised_primary_matrix(space.primaries, space.whitepoint)
        yield f"{mired} : {numbers(np.linalg.inv(to_xyz) @ adapt @ to_xyz)}"


def periodic(amounts, scale):
    """Through the 8 ranges of hue, from red to magenta, on the scale of OpenColorIO where magenta is 0."""
    places = np.array([2, 3, 4, 6, 8, 10, 11, 12]) / 12
    around = np.concatenate([places - 1, places, places + 1])
    return PchipInterpolator(around, np.tile(np.asarray(amounts) * scale, 3))


def hue_curve(kind, spline, base):
    # As many points as OpenColorIO takes: every range, and between those that are close.
    places = np.sort([*range(12), 0.5, 1.5, 2.5, 3.5, 4.5, 9.5, 10.5, 11.5]) / 12
    points = [part for place in places for part in (place, base(place) + float(spline(place)))]
    return ocio.GradingBSplineCurve(points, kind)


def hues():
    """24 amounts of the mixer, then colors from red to blue, before and after."""
    levels = np.linspace(0.05, 0.95, 4)
    colors = np.stack(np.meshgrid(levels, levels, levels), axis=-1).reshape(-1, 3)
    for turns, saturations, lights in [
        ([0.5, 0, 0, 0, 0, 0, 0, 0], [0] * 8, [0] * 8),
        ([0] * 8, [-1, 0.4, 0, 0, 0, 0.7, 0, 0], [0] * 8),
        ([0] * 8, [0] * 8, [0, 0, 1, -1, 0, 0, 0.5, 0]),
        ([-0.3, 0, 0.2, 0.6, 0, -0.5, 0, 0.1], [0.2, 0, -0.5, 0, 0.3, 0, 0, -0.2], [0, 0.4, 0, 0, -0.6, 0.8, 0, 0]),
    ]:
        value = ocio.GradingHueCurve(VIDEO)
        value.hue_hue = hue_curve(ocio.HUE_HUE, periodic(turns, 1 / 12), lambda place: place)
        value.hue_sat = hue_curve(ocio.HUE_SAT, periodic(saturations, 1), lambda place: 1)
        value.hue_lum = hue_curve(ocio.HUE_LUM, periodic(lights, 1), lambda place: 1)
        result = np.clip(run(ocio.GradingHueCurveTransform(value, VIDEO, False), colors), 0, 1)
        yield f"{numbers([turns, saturations, lights])} : {numbers(colors)} : {numbers(result)}"


def main(folder):
    for part in (tone, primary, pchip, white_balance, hues):
        (folder / f"{part.__name__}.txt").write_text("\n".join(part()) + "\n")


main(Path(sys.argv[1]))
