// Monitor discovery runs on the main thread of a short-lived winit process.
use serde::{Deserialize, Serialize};
use winit::{
    application::ApplicationHandler,
    event_loop::{ActiveEventLoop, EventLoop},
    monitor::MonitorHandle,
};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Display {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    /// Friendly name and scale only describe the monitor, they do not identify it.
    #[serde(default)]
    pub alias: String,
    #[serde(default)]
    pub scale: f32,
}
impl PartialEq for Display {
    fn eq(&self, v: &Self) -> bool {
        (&self.name, self.width, self.height, self.x, self.y)
            == (&v.name, v.width, v.height, v.x, v.y)
    }
}
#[cfg(target_os = "macos")]
fn friendly(m: &MonitorHandle) -> Option<String> {
    use winit::platform::macos::MonitorHandleExtMacOS;
    let screen = m.ns_screen()? as *mut objc2::runtime::AnyObject;
    // SAFETY: called on the main thread with the live NSScreen that winit returned.
    unsafe {
        let name: *mut objc2::runtime::AnyObject = objc2::msg_send![screen, localizedName];
        if name.is_null() {
            return None;
        }
        let text: *const std::ffi::c_char = objc2::msg_send![name, UTF8String];
        (!text.is_null()).then(|| {
            std::ffi::CStr::from_ptr(text)
                .to_string_lossy()
                .into_owned()
        })
    }
}
/// Windows calls its monitors `\\.\DISPLAY1`. This finds the name of the model.
#[cfg(windows)]
fn friendly(m: &MonitorHandle) -> Option<String> {
    use windows_sys::Win32::Devices::Display::*;
    let wanted = m.name()?;
    let text = |raw: &[u16]| {
        let end = raw.iter().position(|c| *c == 0).unwrap_or(raw.len());
        String::from_utf16_lossy(&raw[..end])
    };
    // SAFETY: plain data structures, with the sizes that Windows asks for.
    unsafe {
        let (mut paths, mut modes) = (0, 0);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes) != 0 {
            return None;
        }
        let mut path = vec![std::mem::zeroed::<DISPLAYCONFIG_PATH_INFO>(); paths as usize];
        let mut mode = vec![std::mem::zeroed::<DISPLAYCONFIG_MODE_INFO>(); modes as usize];
        if QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut paths,
            path.as_mut_ptr(),
            &mut modes,
            mode.as_mut_ptr(),
            std::ptr::null_mut(),
        ) != 0
        {
            return None;
        }
        path.iter().take(paths as usize).find_map(|p| {
            let mut source: DISPLAYCONFIG_SOURCE_DEVICE_NAME = std::mem::zeroed();
            source.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            source.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
            source.header.adapterId = p.sourceInfo.adapterId;
            source.header.id = p.sourceInfo.id;
            if DisplayConfigGetDeviceInfo(&mut source.header) != 0
                || text(&source.viewGdiDeviceName) != wanted
            {
                return None;
            }
            let mut target: DISPLAYCONFIG_TARGET_DEVICE_NAME = std::mem::zeroed();
            target.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            target.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
            target.header.adapterId = p.targetInfo.adapterId;
            target.header.id = p.targetInfo.id;
            if DisplayConfigGetDeviceInfo(&mut target.header) != 0 {
                return None;
            }
            Some(text(&target.monitorFriendlyDeviceName)).filter(|name| !name.is_empty())
        })
    }
}
#[cfg(not(any(target_os = "macos", windows)))]
fn friendly(_: &MonitorHandle) -> Option<String> {
    None
}
impl Display {
    pub fn describe(m: &MonitorHandle) -> Self {
        let p = m.position();
        let s = m.size();
        Self {
            name: m.name().unwrap_or_else(|| "Monitor".into()),
            width: s.width,
            height: s.height,
            x: p.x,
            y: p.y,
            alias: friendly(m).unwrap_or_default(),
            scale: m.scale_factor() as f32,
        }
    }
    pub fn title(&self) -> &str {
        if self.alias.is_empty() {
            &self.name
        } else {
            &self.alias
        }
    }
    /// Desktop rectangle in logical units, to draw the arrangement of monitors.
    pub fn area(&self) -> [f32; 4] {
        let k = if self.scale > 0. { self.scale } else { 1. };
        [
            self.x as f32 / k,
            self.y as f32 / k,
            self.width as f32 / k,
            self.height as f32 / k,
        ]
    }
    pub fn label(&self) -> String {
        format!("{} · {}×{}", self.title(), self.width, self.height)
    }
    pub fn resolve(&self, available: &[Self]) -> Option<usize> {
        // Never fall back to the first screen or guess between identical models.
        let mut matching = available.iter().enumerate().filter(|(_, m)| *m == self);
        let (i, _) = matching.next()?;
        matching.next().is_none().then_some(i)
    }
    pub fn monitor(&self, el: &ActiveEventLoop) -> Option<MonitorHandle> {
        let monitors: Vec<_> = el.available_monitors().collect();
        let descriptors: Vec<_> = monitors.iter().map(Self::describe).collect();
        self.resolve(&descriptors).map(|i| monitors[i].clone())
    }
}
pub fn scan() {
    struct Scan;
    impl ApplicationHandler for Scan {
        fn resumed(&mut self, el: &ActiveEventLoop) {
            let screens: Vec<_> = el
                .available_monitors()
                .map(|m| Display::describe(&m))
                .collect();
            println!("{}", serde_json::to_string(&screens).unwrap());
            el.exit()
        }
        fn window_event(
            &mut self,
            _: &ActiveEventLoop,
            _: winit::window::WindowId,
            _: winit::event::WindowEvent,
        ) {
        }
    }
    let mut events = EventLoop::builder();
    // The helper must not appear in the Dock or take the focus while it polls.
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        events
            .with_activation_policy(ActivationPolicy::Prohibited)
            .with_activate_ignoring_other_apps(false);
    }
    events.build().unwrap().run_app(&mut Scan).unwrap();
}
pub fn discover() -> Result<Vec<Display>, String> {
    let out = std::env::current_exe()
        .and_then(|exe| {
            lumina::clips::quiet(exe)
                .env_remove("LUMINA_CLOUD_KEY")
                .arg("--displays")
                .output()
        })
        .map_err(|e| e.to_string())?;
    serde_json::from_slice(&out.stdout).map_err(|_| "No se pudieron detectar los monitores.".into())
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    #[default]
    House,
    Stage,
    Lower,
    Identify,
}
impl Role {
    pub fn title(self) -> &'static str {
        match self {
            Self::House => "Adora · Congregación",
            Self::Stage => "Adora · Retorno",
            Self::Lower => "Adora · OBS Lower Thirds",
            Self::Identify => "Adora · Identificación",
        }
    }
}
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Route {
    #[serde(default)]
    pub preview: bool,
    pub role: Role,
    pub display: Option<Display>,
    pub hd: bool,
}
#[test]
fn missing_and_ambiguous_screens_are_not_substituted() {
    let a = Display {
        name: "Panel".into(),
        width: 1920,
        height: 1080,
        x: 0,
        y: 0,
        ..Default::default()
    };
    let b = Display {
        x: 1920,
        ..a.clone()
    };
    assert_eq!(b.resolve(std::slice::from_ref(&a)), None);
    assert_eq!(b.resolve(&[b.clone(), b.clone()]), None);
    assert_eq!(b.resolve(&[a, b.clone()]), Some(1));
    // A saved monitor from an earlier version has no alias and still matches.
    let named = Display {
        alias: "TV".into(),
        scale: 2.,
        ..b.clone()
    };
    assert_eq!(b.resolve(std::slice::from_ref(&named)), Some(0));
    assert_eq!(named.area(), [960., 0., 960., 540.]);
}
