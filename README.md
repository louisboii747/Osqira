# Osqira

**Computing without compromise.**

A free, open-source Linux desktop environment in the making. Osqira's planned foundation combines **Rust**, **Wayland**, **Smithay**, and **GPU-accelerated rendering** to pursue a responsive, cohesive desktop experience.

> **Pre-development:** this repository currently contains documentation and a license only. There is no desktop implementation, build system, or runnable release yet. The architecture, features, and milestones below describe the intended direction, not working functionality.

## The vision

Osqira aims to make everyday Linux computing feel considered: clear interfaces, consistent interactions, and a desktop that responds naturally to the way you work.

The project is intended to be free to use and developed as open-source software, with room for contributors to help shape both the engineering and the experience.

- **A cohesive desktop.** Window management, navigation, and settings should feel like parts of one system.
- **Responsiveness by design.** GPU-accelerated rendering and careful resource use are engineering goals. Performance claims will need measurements once an implementation exists.
- **User control.** Sensible defaults should leave space for different workflows and preferences.
- **Transparent development.** Document decisions, make progress visible, and keep the roadmap honest about what is ready.

## Current status

The repository contains this README and an [MIT license](LICENSE). No Rust source, Cargo manifest, compositor, desktop shell, tests, or installation packages are present yet.

There are no build or installation instructions at this stage because there is nothing runnable to build. Supported distributions, graphics hardware, system requirements, and release dates have not been established.

## Planned technical foundation

These are intended technology choices, not dependencies already integrated into the repository.

| Area | Intended direction |
| --- | --- |
| Platform | Linux |
| Core implementation | Rust |
| Display protocol | Wayland |
| Compositor framework | Smithay |
| Rendering | GPU-accelerated compositing and desktop visuals |
| Desktop experience | A cohesive shell, window management, and settings |

The planned compositor will use Smithay as its foundation, with the desktop shell providing the interface for launching applications, navigating windows, and managing the session. Component boundaries, rendering APIs, and integration details still need to be designed and validated.

## Planned desktop experience

The following is proposed scope for the desktop, not a list of available features:

- **Window management and workspaces:** organise applications and move between tasks.
- **Desktop shell:** a panel, application launcher, and consistent navigation.
- **System controls:** settings and access to essential session functions.
- **Visual consistency:** a shared design language, coherent styling, and purposeful motion.
- **Accessible interaction:** keyboard navigation and accessibility considered throughout the design.

Exact behaviour and priorities remain open as the first prototype takes shape. None of these features is implemented in the current repository.

## Proposed roadmap

All milestones below are planned. Their scope and order may change as development reveals constraints.

1. **Establish the foundation**
   Define the architecture, create the Rust project structure, and document the development environment.
2. **Bring up a compositor prototype**
   Establish a minimal Smithay-based Wayland session, then validate rendering, input, and application surfaces.
3. **Build the desktop shell**
   Introduce basic window management, workspaces, application launching, and a panel.
4. **Connect the desktop experience**
   Develop settings and session controls, refine the visual language, and evaluate accessibility and system integration.
5. **Prepare for wider testing**
   Measure performance, test hardware compatibility, document limitations, and establish packaging and release processes.

## Contributing

Osqira is at the stage where focused design and engineering proposals are especially useful. Areas to help shape include Rust and Wayland architecture, desktop interaction design, accessibility, and development documentation.

For now, use this repository as the project reference. A contribution guide, development setup, and code submission workflow have not been established yet. When proposing work, explain the problem, the expected behaviour, and a small first step that could be evaluated. Keep proposals clearly labelled as proposals until they are implemented.

Build and testing guidance will be added alongside the first working code.

## License

Osqira is licensed under the [MIT License](LICENSE).

Copyright (c) 2026 Louis Hinchliffe.
