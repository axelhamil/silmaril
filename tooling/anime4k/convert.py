#!/usr/bin/env python3
"""Turns two networks of Anime4K, published as mpv shaders, into the WGSL of modules/render/src/infrastructure/wgpu/shaders/anime4k.

    python3 -I tooling/anime4k/convert.py            downloads the pinned sources
    python3 -I tooling/anime4k/convert.py --check    only says whether the shaders of the repository are up to date

The weights are copied as they are written. Passes that read the same pictures become one pass with several outputs,
which saves reading them again.
"""

import argparse
import hashlib
import re
import sys
import urllib.request
from pathlib import Path

REPOSITORY = "bloc97/Anime4K"
REVISION = "7684e9586f8dcc738af08a1cdceb024cc184f426"
SOURCES = {
    "restore_cnn_s": (
        "glsl/Restore/Anime4K_Restore_CNN_S.glsl",
        "97c24dc370ab300c108bfaa09db7f175aeff343674842c299cf3940a3d330427",
    ),
    "upscale_cnn_x2_vl": (
        "glsl/Upscale/Anime4K_Upscale_CNN_x2_VL.glsl",
        "5638fe31c37c151a3443fea3451a3ef91af073f4dbb9615f6c0d1e29db11493d",
    ),
}
DESTINATION = Path(__file__).resolve().parents[2] / "modules/render/src/infrastructure/wgpu/shaders/anime4k"

MACRO = re.compile(r"#define (go?_\d+)(?:\(x_off, y_off\))? (.+)")
READ = re.compile(r"(-?)\(?(\w+?)_tex(?:Off)?\(")
TERM = re.compile(r"(?:vec4 result =|result \+=) mat4\(([^()]+)\) \* (go?_\d+)(?:\((-?\d)\.0, (-?\d)\.0\))?;")
BIAS = re.compile(r"result \+= vec4\(([^()]+)\);")
RESIDUAL = "return result + MAIN_tex(MAIN_pos);"

HELPERS = """\
fn texel(image: texture_2d<f32>, at: vec2i) -> vec4f {
  return textureLoad(image, clamp(at, vec2i(0), vec2i(textureDimensions(image)) - 1), 0);
}
"""

DEPTH_TO_SPACE = """
// Each output pixel takes its share of the 3 pictures, one per colour, added to the bilinear enlargement.
@fragment
fn depth_to_space(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let at = vec2i(position.xy);
  let near = at / 2;
  let part = at % 2;
  let far = near + part * 2 - 1;
  let row = mix(texel(input_0, near), texel(input_0, vec2i(far.x, near.y)), 0.25);
  let next_row = mix(texel(input_0, vec2i(near.x, far.y)), texel(input_0, far), 0.25);
  let index = part.y * 2 + part.x;
  let detail = vec3f(texel(input_1, near)[index], texel(input_2, near)[index], texel(input_3, near)[index]);
  return vec4f(saturate(mix(row, next_row, 0.25).rgb + detail), 1.0);
}
"""


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--source", type=Path, help="a checkout of Anime4K, instead of a download")
    parser.add_argument("--check", action="store_true")
    arguments = parser.parse_args()

    stale = []
    for name, (path, checksum) in SOURCES.items():
        shader = convert(read(path, checksum, arguments.source), path, checksum)
        destination = DESTINATION / f"{name}.wgsl"
        if not arguments.check:
            destination.write_text(shader)
        elif destination.read_text() != shader:
            stale.append(destination.name)

    if stale:
        sys.exit(f"not what the script writes: {', '.join(stale)}")


def read(path, checksum, checkout):
    if checkout:
        content = (checkout / path).read_bytes()
    else:
        url = f"https://raw.githubusercontent.com/{REPOSITORY}/{REVISION}/{path}"
        with urllib.request.urlopen(url, timeout=30) as answer:
            content = answer.read()

    if hashlib.sha256(content).hexdigest() != checksum:
        sys.exit(f"{path} is not the pinned file")
    return content.decode()


def convert(source, path, checksum):
    notice, *passes = re.split(r"^//!DESC .*\n", source, flags=re.MULTILINE)
    notice = re.sub(r"\n\n", "\n//\n", notice.strip())
    layers = merge([parse(text) for text in passes])
    inputs = max(len(layer["binds"]) for layer in layers)
    outputs = sorted({len(layer["outputs"]) for layer in layers} - {0, 1})

    parts = [
        f"// Written by tooling/anime4k/convert.py, do not edit.\n// Source: https://github.com/{REPOSITORY}/blob/"
        f"{REVISION}/{path}\n// SHA-256: {checksum}\n//\n{notice}\n",
        "".join(f"@group(0) @binding({i}) var input_{i}: texture_2d<f32>;\n" for i in range(inputs)),
        HELPERS,
        *(outputs_struct(count) for count in outputs),
    ]
    return "\n".join(parts) + "".join(map(write, layers))


def parse(text):
    """One pass: the pictures it reads, the one it writes, and its sum of products."""
    directives = re.findall(r"^//!(\w+) (.+)$", text, flags=re.MULTILINE)
    layer = {
        "binds": [value for key, value in directives if key == "BIND"],
        "save": next(value for key, value in directives if key == "SAVE"),
        "outputs": [],
    }
    body = [line.strip() for line in text.splitlines() if line.strip() and not line.startswith("//!")]
    if "Depth" in text or any(line.startswith("vec2 f0") for line in body):
        return layer

    macros, terms, bias, is_residual = {}, [], None, False
    for line in body:
        if match := MACRO.fullmatch(line):
            macros[match[1]] = operand(match[2], layer["binds"])
        elif match := TERM.fullmatch(line):
            terms.append((match[1], macros[match[2]], (int(match[3] or 0), int(match[4] or 0))))
        elif match := BIAS.fullmatch(line):
            bias = match[1]
        elif line == RESIDUAL:
            is_residual = True
        elif line not in ("vec4 hook() {", "return result;", "}"):
            sys.exit(f"unknown line: {line[:120]}")

    layer["outputs"] = [(terms, bias, is_residual)]
    return layer


def operand(text, binds):
    """What a macro reads: the index of the picture, and which half of its values it keeps."""
    match = READ.search(text)
    part = "" if "max(" not in text else "negative" if match[1] else "positive"
    return binds.index(match[2]), part


def merge(layers):
    merged = []
    for layer in layers:
        last = merged[-1] if merged else None
        if last and layer["outputs"] and last["binds"] == layer["binds"]:
            last["outputs"] += layer["outputs"]
        else:
            merged.append(layer)
    return merged


def outputs_struct(count):
    fields = "".join(f"  @location({i}) out_{i}: vec4f,\n" for i in range(count))
    return f"struct Outputs{count} {{\n{fields}}}\n"


def write(layer):
    outputs = layer["outputs"]
    if not outputs:
        return DEPTH_TO_SPACE

    name = "restored" if layer["save"] == "MAIN" else layer["save"].removesuffix("_tf")
    result = f"Outputs{len(outputs)}" if len(outputs) > 1 else "@location(0) vec4f"
    lines = [
        "@fragment",
        f"fn {name}(@builtin(position) position: vec4f) -> {result} {{",
        "  let at = vec2i(position.xy);",
    ]

    names = {}
    for terms, _, _ in outputs:
        for _, (index, part), offset in terms:
            if (index, offset) not in names:
                names[index, offset] = read_name = f"t{len(names)}"
                lines.append(f"  let {read_name} = texel(input_{index}, at + vec2i({offset[0]}, {offset[1]}));")

    wrap = {"": "{}", "positive": "max({}, vec4f(0.0))", "negative": "max(-{}, vec4f(0.0))"}
    for number, (terms, bias, is_residual) in enumerate(outputs):
        lines.append(f"  var out_{number} = vec4f({bias});")
        for weights, (index, part), offset in terms:
            value = wrap[part].format(names[index, offset])
            lines.append(f"  out_{number} += mat4x4f({weights}) * {value};")
        if is_residual:
            residual = layer["binds"].index("MAIN")
            lines.append(f"  out_{number} = vec4f(saturate(out_{number}.rgb + texel(input_{residual}, at).rgb), 1.0);")

    returned = ", ".join(f"out_{number}" for number in range(len(outputs)))
    lines.append(f"  return {result}({returned});" if len(outputs) > 1 else f"  return {returned};")
    return "\n" + "\n".join(lines) + "\n}\n"


if __name__ == "__main__":
    main()
