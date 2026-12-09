use std::collections::HashMap;
use std::path::Path;

use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView};
use thiserror::Error;
use zbus::zvariant::{OwnedValue, Structure, Value};

use crate::services::settings::APP_NAME;

pub const NOTIFICATIONS_INTERFACE: &str = "org.freedesktop.Notifications";
pub const NOTIFICATIONS_PATH: &str = "/org/freedesktop/Notifications";
pub const MAX_IMAGE_SIZE: u32 = 1024;
pub const DEFAULT_EXPIRE_TIMEOUT: i32 = -1;

#[derive(Debug, Error)]
pub enum NotificationError {
    #[error("failed to connect to session bus: {0}")]
    BusConnection(#[from] zbus::Error),
    #[error("failed to open image: {0}")]
    ImageIo(#[from] std::io::Error),
    #[error("failed to decode image: {0}")]
    ImageDecode(#[from] image::ImageError),
    #[error("transport error: {0}")]
    Transport(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageData {
    pub width: i32,
    pub height: i32,
    pub rowstride: i32,
    pub has_alpha: bool,
    pub bits_per_sample: i32,
    pub channels: i32,
    pub data: Vec<u8>,
}

impl ImageData {
    pub fn to_zvariant(&self) -> OwnedValue {
        let structure = Structure::from((
            self.width,
            self.height,
            self.rowstride,
            self.has_alpha,
            self.bits_per_sample,
            self.channels,
            self.data.clone(),
        ));
        Value::from(structure)
            .try_into()
            .expect("ImageData structure is always valid OwnedValue")
    }
}

#[derive(Debug, Clone, Default)]
pub struct NotificationHints {
    pub image_path: Option<String>,
    pub image_data: Option<ImageData>,
}

impl NotificationHints {
    pub fn is_empty(&self) -> bool {
        self.image_path.is_none() && self.image_data.is_none()
    }

    pub fn to_dbus_map(&self) -> HashMap<String, OwnedValue> {
        let mut map = HashMap::new();
        if let Some(ref path) = self.image_path {
            if let Ok(val) = Value::from(path.as_str()).try_into() {
                map.insert("image-path".to_string(), val);
            }
        }
        if let Some(ref data) = self.image_data {
            map.insert("image-data".to_string(), data.to_zvariant());
        }
        map
    }
}

#[derive(Debug, Clone)]
pub struct NotifyRequest {
    pub app_name: String,
    pub replaces_id: u32,
    pub app_icon: String,
    pub summary: String,
    pub body: String,
    pub actions: Vec<String>,
    pub hints: NotificationHints,
    pub expire_timeout: i32,
}

impl NotifyRequest {
    pub fn new(title: &str, body: &str, hints: NotificationHints) -> Self {
        Self {
            app_name: APP_NAME.to_string(),
            replaces_id: 0,
            app_icon: APP_NAME.to_string(),
            summary: title.to_string(),
            body: body.to_string(),
            actions: Vec::new(),
            hints,
            expire_timeout: DEFAULT_EXPIRE_TIMEOUT,
        }
    }
}

pub trait NotificationTransport {
    fn notify(&self, req: &NotifyRequest) -> Result<u32, NotificationError>;
}

pub struct ZbusTransport {
    conn: zbus::blocking::Connection,
}

impl ZbusTransport {
    pub fn connect_session() -> Result<Self, NotificationError> {
        let conn = zbus::blocking::Connection::session()?;
        Ok(Self { conn })
    }
}

impl NotificationTransport for ZbusTransport {
    fn notify(&self, req: &NotifyRequest) -> Result<u32, NotificationError> {
        let hints = req.hints.to_dbus_map();
        let actions: Vec<&str> = req.actions.iter().map(String::as_str).collect();
        let reply = self.conn.call_method(
            Some(NOTIFICATIONS_INTERFACE),
            NOTIFICATIONS_PATH,
            Some(NOTIFICATIONS_INTERFACE),
            "Notify",
            &(
                req.app_name.as_str(),
                req.replaces_id,
                req.app_icon.as_str(),
                req.summary.as_str(),
                req.body.as_str(),
                actions,
                hints,
                req.expire_timeout,
            ),
        )?;
        let id: u32 = reply.body().deserialize()?;
        Ok(id)
    }
}

pub fn send(title: &str, body: &str, image_path: &str) -> Result<(), NotificationError> {
    let transport = ZbusTransport::connect_session()?;
    send_with_transport(&transport, title, body, image_path)
}

pub fn send_with_transport<T: NotificationTransport>(
    transport: &T,
    title: &str,
    body: &str,
    image_path: &str,
) -> Result<(), NotificationError> {
    if !image_path.is_empty() {
        let req = NotifyRequest::new(title, body, build_hints(image_path));
        if transport.notify(&req).is_ok() {
            return Ok(());
        }
    }
    let req = NotifyRequest::new(title, body, NotificationHints::default());
    transport.notify(&req).map(|_| ())
}

pub fn build_hints(image_path: &str) -> NotificationHints {
    if image_path.is_empty() {
        return NotificationHints::default();
    }
    NotificationHints {
        image_path: Some(image_path.to_string()),
        image_data: build_image_data(Path::new(image_path)).ok(),
    }
}

pub fn build_image_data(path: &Path) -> Result<ImageData, NotificationError> {
    let img = image::open(path)?;
    let img = scale_down(img, MAX_IMAGE_SIZE);
    let (width, height) = img.dimensions();
    let rgba = img.to_rgba8();
    let rowstride = (width * 4) as i32;

    Ok(ImageData {
        width: width as i32,
        height: height as i32,
        rowstride,
        has_alpha: true,
        bits_per_sample: 8,
        channels: 4,
        data: rgba.into_raw(),
    })
}

pub(crate) fn scale_down(img: DynamicImage, max_size: u32) -> DynamicImage {
    let (width, height) = img.dimensions();
    if width <= max_size && height <= max_size {
        return img;
    }

    let longest = width.max(height);
    let scaled_width = (width * max_size / longest).max(1);
    let scaled_height = (height * max_size / longest).max(1);
    img.resize_exact(scaled_width, scaled_height, FilterType::Nearest)
}
