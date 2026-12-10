use std::{error::Error, process::ExitCode};

#[cfg(target_os = "linux")]
use std::sync::Arc;

#[cfg(target_os = "linux")]
use smithay::{
    backend::{
        SwapBuffersError,
        renderer::{Color32F, Frame, Renderer, gles::GlesRenderer},
        winit::{WinitEvent, WinitGraphicsBackend, init_from_attributes},
    },
    delegate_compositor, delegate_shm,
    reexports::{
        calloop::{EventLoop, Interest, Mode, PostAction, generic::Generic},
        wayland_server::{
            Client, Display,
            backend::ClientData,
            protocol::{wl_buffer::WlBuffer, wl_surface::WlSurface},
        },
        winit::{dpi::PhysicalSize, window::Window},
    },
    utils::{Rectangle, Transform},
    wayland::{
        buffer::BufferHandler,
        compositor::{CompositorClientState, CompositorHandler, CompositorState},
        shm::{ShmHandler, ShmState},
        socket::ListeningSocketSource,
    },
};

#[cfg(target_os = "linux")]
struct State {
    compositor_state: CompositorState,
    shm_state: ShmState,
    exit: Option<Result<(), SwapBuffersError>>,
}

#[cfg(target_os = "linux")]
#[derive(Default)]
struct ClientState {
    compositor_state: CompositorClientState,
}

#[cfg(target_os = "linux")]
impl ClientData for ClientState {}

#[cfg(target_os = "linux")]
impl CompositorHandler for State {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        &client.get_data::<ClientState>().unwrap().compositor_state
    }

    fn commit(&mut self, _surface: &WlSurface) {}
}

#[cfg(target_os = "linux")]
impl ShmHandler for State {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

#[cfg(target_os = "linux")]
impl BufferHandler for State {
    fn buffer_destroyed(&mut self, _buffer: &WlBuffer) {}
}

#[cfg(target_os = "linux")]
delegate_compositor!(State);
#[cfg(target_os = "linux")]
delegate_shm!(State);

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
    let _egl = unsafe { libloading::Library::new("libEGL.so.1") }
        .map_err(|error| format!("could not load libEGL.so.1: {error}"))?;
    let attributes = Window::default_attributes()
        .with_title("Osqira")
        .with_inner_size(PhysicalSize::new(1280, 800))
        .with_resizable(true);
    let (mut backend, window_events) = init_from_attributes::<GlesRenderer>(attributes)?;

    let mut event_loop = EventLoop::try_new()?;
    let handle = event_loop.handle();
    backend.window().request_redraw();
    handle.insert_source(window_events, move |event, _, state: &mut State| {
        if state.exit.is_some() {
            return;
        }

        match event {
            WinitEvent::CloseRequested => state.exit = Some(Ok(())),
            WinitEvent::Resized { .. } => backend.window().request_redraw(),
            WinitEvent::Redraw => {
                if let Err(error) = redraw(&mut backend) {
                    state.exit = Some(Err(error));
                }
            }
            _ => {}
        }
    })?;

    let display = Display::<State>::new()?;
    let mut display_handle = display.handle();
    let mut state = State {
        compositor_state: CompositorState::new::<State>(&display_handle),
        shm_state: ShmState::new::<State>(&display_handle, []),
        exit: None,
    };
    let socket = ListeningSocketSource::new_auto()?;
    let socket_name = socket.socket_name().to_string_lossy().into_owned();
    handle.insert_source(socket, move |stream, _, _| {
        if let Err(error) = display_handle.insert_client(stream, Arc::new(ClientState::default())) {
            eprintln!("Osqira: could not register Wayland client: {error}");
        }
    })?;
    handle.insert_source(
        Generic::new(display, Interest::READ, Mode::Level),
        |_, display, state| {
            // SAFETY: Dispatch and flush keep the registered display and its file descriptor alive.
            let display = unsafe { display.get_mut() };
            display.dispatch_clients(state)?;
            display.flush_clients()?;
            Ok(PostAction::Continue)
        },
    )?;
    eprintln!("Osqira: listening on Wayland socket {socket_name}");

    loop {
        event_loop.dispatch(None, &mut state)?;
        if let Some(result) = state.exit {
            return result.map_err(Into::into);
        }
    }
}

#[cfg(target_os = "linux")]
fn redraw(backend: &mut WinitGraphicsBackend<GlesRenderer>) -> Result<(), SwapBuffersError> {
    let size = backend.window_size();
    if size.is_empty() {
        return Ok(());
    }

    {
        let (renderer, mut framebuffer) = backend.bind()?;
        let mut frame = renderer.render(&mut framebuffer, size, Transform::Normal)?;
        frame.clear(
            Color32F::new(0.055, 0.063, 0.078, 1.0),
            &[Rectangle::from_size(size)],
        )?;
        let _ = frame.finish()?;
    }

    backend.submit(None)
}

#[cfg(not(target_os = "linux"))]
fn run() -> Result<(), Box<dyn Error>> {
    Err("the Winit backend requires a Linux Wayland or X11 session".into())
}
