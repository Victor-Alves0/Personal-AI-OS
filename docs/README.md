# Documentation

The project is organized in four areas. Security runs through all of them.

| Area | Answers | Includes | State |
|---|---|---|---|
| [**Architecture**](architecture/README.md) | How does it work, and why? | How it works, reasons, security, extensions | [Current version](architecture/README.md) |
| **Costs** | What does it consume and cost? | Computing, tools, self-hosting | First measurements in [study 006](research/006-thesaurus.md) |
| **Maintenance** | How does it stay working and safe? | Updates, fixes, key and algorithm rotation | To do |
| **Sync** | How to never lose it and use it anywhere? | Platforms, diversification, copies, **restoring** | Through folders, clouds and repositories: [how it works](architecture/README.md#copies-and-sync) |

- **Encryption** is split: its design belongs to Architecture, because it changes the files; rotating keys and algorithms belongs to Maintenance.
- A copy only counts after proving that it **restores**.
- **Diversification** follows 3-2-1: three copies, in two kinds of place, one away from home.

The studies behind the decisions are in [`research`](research/README.md).
