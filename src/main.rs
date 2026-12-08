use std::{error::Error, process::ExitCode};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Osqira: {error}");
            let mut cause = error.source();
            while let Some(error) = cause {
                eprintln!("  {error}");
                cause = error.source();
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(target_os = "linux")]
fn run() -> Result<(), Box<dyn Error>> {
    use smithay::{
        backend::{
            SwapBuffersError,
            renderer::gles::GlesRenderer,
            winit::{WinitEvent, init_from_attributes},
        },
        reexports::{
            calloop::EventLoop,
            winit::{dpi::PhysicalSize, window::Window},
        },
    };

    let _egl = unsafe { libloading::Library::new("libEGL.so.1") }
        .map_err(|error| format!("could not load libEGL.so.1: {error}"))?;
    let attributes = Window::default_attributes()
        .with_title("Osqira")
        .with_inner_size(PhysicalSize::new(1280, 800))
        .with_resizable(true);
    let (mut backend, window_events) = init_from_attributes::<GlesRenderer>(attributes)?;

    let mut event_loop = EventLoop::try_new()?;
    backend.window().request_redraw();
    event_loop.handle().insert_source(
        window_events,
        move |event, _, exit: &mut Option<Result<(), SwapBuffersError>>| {
            if exit.is_some() {
                return;
            }

            match event {
                WinitEvent::CloseRequested => *exit = Some(Ok(())),
                WinitEvent::Resized { .. } => backend.window().request_redraw(),
                WinitEvent::Redraw if !backend.window_size().is_empty() => {
                    let result = backend
                        .bind()
                        .map(|_| ())
                        .and_then(|()| backend.submit(None));
                    if let Err(error) = result {
                        *exit = Some(Err(error));
                    }
                }
                _ => {}
            }
        },
    )?;

    let mut exit = None;
    loop {
        event_loop.dispatch(None, &mut exit)?;
        if let Some(result) = exit {
            return result.map_err(Into::into);
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn run() -> Result<(), Box<dyn Error>> {
    Err("the Winit backend requires a Linux Wayland or X11 session".into())
}
