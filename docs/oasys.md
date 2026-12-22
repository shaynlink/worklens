# Oasys integration

Worklens integrates [Oasys](https://github.com/shaynlink/oasys) as the local, Docker-free development-platform engine on Apple Silicon macOS. It finds the `oasys` command in the normal process path and in `~/.oasys/bin`, so packaged desktop apps do not depend on shell-startup files.

## Discovery and health

The engine is discovered when either `oasys` is available or the selected repository contains `oasys.yaml`. Its realtime card runs `oasys doctor --json` and displays each reported prerequisite. When a manifest is present, Worklens also shows its project, environment and TLD as declared configuration.

The card does not read Oasys' internal LiliaDB directly. State is obtained only through the supported CLI, preserving Oasys' ownership of its data and upgrades.

## Read-only controls

The Oasys card exposes the following output in Worklens without changing the environment:

| Control | Oasys command |
| --- | --- |
| Doctor | `oasys doctor` |
| Manifest | `oasys validate --file oasys.yaml` |
| Services / cluster / CRI | `oasys service status` / `oasys cluster status` / `oasys cri status` |
| Network plan | `oasys cri recover-network --dry-run` |
| Platform / tools | `oasys platform status` / `oasys platform tools` |
| Routes / DNS | `oasys gateway routes` / `oasys dns list` |
| State / identity | `oasys state status` / `oasys auth whoami` |
| Plan | `oasys env apply --file oasys.yaml --dry-run` |

Command output is shown in the engine output panel. Worklens runs these commands only for a trusted repository and through its executable-permission gate.

## Safety boundary

Worklens intentionally does not offer actions that create or delete a cluster, install platform components, apply an environment, alter DNS, restart services, log out, or recover the network. Those operations change local infrastructure, may need elevated authorization, and must be run explicitly through Oasys itself.

In particular, the **Network plan** action only renders the recovery diagnostics. It never invokes the privileged recovery command. Use the Oasys runbook to decide whether recovery is appropriate.
