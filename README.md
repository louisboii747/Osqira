<p align="center">
  <img src="assets/osqira-logo.png" alt="Osqira logo" width="144" height="144">
</p>

<h1 align="center">Osqira</h1>

<p align="center">
  <a href="#development-status"><img src="assets/badges/status.svg" alt="Status: pre-development"></a>
  <a href="#planned-foundation"><img src="assets/badges/stack.svg" alt="Planned stack: Rust, Wayland and Smithay"></a>
  <a href="LICENSE"><img src="assets/badges/license.svg" alt="License: MIT"></a>
</p>

Osqira is a free, open-source Linux desktop project. The plan is to build it in Rust, using Wayland and Smithay, with GPU-accelerated rendering.

## Development status

Osqira is in pre-development. The current Rust prototype uses Smithay to run as a nested Wayland compositor inside an existing Linux desktop session. It renders XDG toplevels backed by shared-memory buffers. Newly mapped windows cascade in 32-pixel steps and appear above earlier windows.

## Build and run

Install a Rust toolchain that supports the 2024 edition. On Ubuntu and Debian, install the native dependencies and build from the repository root.

```sh
sudo apt install build-essential libxkbcommon-dev libegl1
cargo build --locked
```

Smithay links against `libxkbcommon`. If the linker reports `unable to find library -lxkbcommon`, install `libxkbcommon-dev` for the linker file.

Run the prototype from a Wayland or X11 desktop session.

```sh
cargo run --locked
```

To try client rendering, run `WAYLAND_DISPLAY=wayland-1 weston-simple-shm` in a second terminal, substituting the socket name printed by Osqira. Run the same command in another terminal to check placement and stacking. Stop the second client with Ctrl+C to reveal the first window.

## The desktop we want to build

Window management, application launching, and settings should follow the same conventions. Sensible defaults should make the desktop easy to get started with, while leaving room for different workflows. We want to keep resource use low and interactions responsive, then measure both as the implementation develops.

The proposed desktop includes:

- Window management and workspaces for organising applications.
- A panel, application launcher, and consistent navigation.
- Settings and controls for essential session functions.
- Consistent styling and motion that helps explain what changed on screen.
- Keyboard navigation and accessibility considered from the start.

The details are open to discussion. Early prototypes will help decide which ideas work and what needs to change.

## Planned foundation

| Area | Intended choice |
| --- | --- |
| Platform | Linux |
| Language | Rust |
| Display protocol | Wayland |
| Compositor framework | Smithay |
| Rendering | GPU-accelerated compositing and desktop visuals |

The compositor will use Smithay as its foundation. The shell will handle application launching, window navigation, and session controls. Component boundaries, rendering APIs, and system integration still need to be worked out and tested.

## Proposed roadmap

These milestones describe the intended order of work. None is complete, and the scope may change.

1. Define the architecture, create the Rust project structure, and document the development environment.
2. Build a minimal Smithay-based Wayland session and test rendering, input, and application surfaces.
3. Add window management, workspaces, an application launcher, and a panel.
4. Develop settings and session controls, then test accessibility and system integration.
5. Measure performance, test hardware compatibility, and prepare packaging and release documentation.

## Contributing

At this stage, useful contributions include architecture proposals, desktop interaction designs, accessibility requirements, and documentation. For a proposal, describe the problem, the expected behaviour, and a small first step we can evaluate.

Keep proposed work labelled as planned until it is available in the repository.

## License

Osqira is licensed under the [MIT License](LICENSE).

Copyright (c) 2026 Louis Hinchliffe.
