# Security

## Reporting a vulnerability

Report a vulnerability privately, through GitHub's private vulnerability reporting:
[open a report](https://github.com/akahmys/stampo/security/advisories/new) from the
repository's Security tab. Do not report one in a public issue.

Say which crate and version or commit, and give the input that shows it, or the steps that
make it, and what happened. One person maintains stampo: a report is answered once it is
read, and no time is promised.

## What is in scope

stampo reads bytes it cannot trust: a graph's canonical JSON (`stampo_param::read` and
`read_with`), the expressions of its formulas, and what OpenCASCADE's DRAWEXE writes of a
STEP file (`stampo_brep`'s `read`). Each is to return a value or an error. A report is in
scope when such bytes make stampo

- panic, or abort;
- run without end, or use memory or time out of all proportion to the input.

Out of scope: a fault of OpenCASCADE itself, reading a STEP file as a program apart, and a
graph built in code past the limits a read holds it to.

## Supported versions

`main` alone is fixed. stampo is under development, not published to crates.io, and an
earlier version receives no fix.
