# ADR-006: Terminal capability, `TERM`, and terminfo policy

- Status: Needs evaluation
- Date: 2026-11-14

## Context
Interactive applications rely on advertised terminal capabilities (`TERM`, `COLORTERM`, terminfo/termcap data) to select control sequences and features (colors, keypad/application modes, mouse reporting, bracketed paste, etc.). Advertising capabilities that Termora does not actually implement causes broken behavior; under-advertising can reduce functionality. The chosen terminal engine (ADR-002) and implemented features will determine the truthful capability set.

## Decision
**Needs evaluation.** Define and implement a capability policy such that:
1. **Truthful advertisement:** set `TERM`/related environment variables and provide/use terminfo entries only for capabilities Termora verifiably supports.
2. **Incremental evolution:** start with a conservative, well-supported baseline compatible with the engine and implemented features; expand capabilities only with tests.
3. **Documentation:** maintain a user/developer-visible capability matrix (features, modes, known limitations) per release.
4. **Distribution/installation:** evaluate whether Termora ships a custom terminfo entry, relies on existing entries (e.g. `xterm-256color`-compatible subset where truthful), or both — considering packaging and remote/SSH scenarios.

Verification required:
- Compatibility tests with target shells and TUI apps (bash/zsh/fish, vim/nvim, tmux, htop/btop, ssh, REPLs).
- Correct behavior for colors, cursor keys, function keys, mouse (when enabled), alternate screen, and bracketed paste as implemented.
- No claims of unsupported protocols (e.g. Kitty graphics) via environment/capabilities until implemented and tested.

## Alternatives considered
- **Advertise a feature-rich `TERM` early:** rejected due to high risk of incorrect behavior.
- **Single fixed minimal `TERM` forever:** simple but may unnecessarily limit compatible apps; acceptable only if intentional and documented.
- **Custom terminfo from day one:** useful for accuracy but adds packaging/distribution complexity; decide based on evaluation.

## Consequences
- **Positive:** higher real-world compatibility and fewer "works in X terminal but not Termora" surprises caused by false advertising.
- **Negative/risks:** some apps may not enable features until capabilities are implemented; requires ongoing test maintenance.
- **Mitigations:** capability-gated feature rollout, regression tests per mode, clear known-limitations documentation.

## References
- `DESIGN.md` §4.1, §10.5, §22
- terminfo/termcap and xterm compatibility documentation (verify authoritative sources for chosen entries)
- Engine capability behavior for the selected version (ADR-002)
