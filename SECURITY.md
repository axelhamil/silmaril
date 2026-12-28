# Security Policy

## Supported versions

Silmaril has no release yet: only the tip of `develop` is supported. Once releases exist, only the latest one will be.

## Reporting a vulnerability

Report it through [GitHub private vulnerability reporting](https://github.com/axelhamil/silmaril/security/advisories/new). Do not open a public issue.

Useful in a report: the Silmaril version or commit, the system and compositor, the GPU and its driver, and the steps that trigger it. Never attach an NVIDIA file or extracted weights: describe the file by its version and size.

## Scope

Silmaril's code, the vendored engine as built here, the build and the CI workflows. Typical concerns:

- a crafted file given to `silmaril model import` that does more than fail with an error: the file is only parsed, never executed;
- a captured picture leaving the computer or written to disk without being asked;
- the overlay taking input meant for the window below it.

Vulnerabilities in the GPU driver, the compositor or the browser belong to their own projects. One in [OpenDLSS-NR](https://github.com/maanHimself/OpenDLSS-NR) itself is best reported there too.
