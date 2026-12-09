use std::cell::RefCell;
use std::fs;
use std::path::Path;

use image::{ImageBuffer, Rgba};
use tempfile::TempDir;

use super::service::*;
use crate::services::settings::APP_NAME;

fn write_png(path: &Path, width: u32, height: u32, fill: impl Fn(u32, u32) -> Rgba<u8>) {
    let img = ImageBuffer::from_fn(width, height, fill);
    img.save(path).unwrap();
}

struct MockTransport {
    requests: RefCell<Vec<NotifyRequest>>,
    fail_with_hints: bool,
    fail_always: bool,
}

impl MockTransport {
    fn new() -> Self {
        Self {
            requests: RefCell::new(Vec::new()),
            fail_with_hints: false,
            fail_always: false,
        }
    }
}

impl NotificationTransport for MockTransport {
    fn notify(&self, req: &NotifyRequest) -> Result<u32, NotificationError> {
        self.requests.borrow_mut().push(req.clone());
        if self.fail_always {
            return Err(NotificationError::Transport("bus down".to_string()));
        }
        if self.fail_with_hints && !req.hints.is_empty() {
            return Err(NotificationError::Transport("hints rejected".to_string()));
        }
        Ok(1)
    }
}

#[test]
fn build_image_data_reads_pixels_and_metadata() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("shot.png");
    write_png(&path, 40, 30, |x, y| {
        Rgba([(x * 3) as u8, (y * 5) as u8, 0x40, 0xff])
    });

    let data = build_image_data(&path).unwrap();
    assert_eq!(data.width, 40);
    assert_eq!(data.height, 30);
    assert_eq!(data.rowstride, 160);
    assert!(data.has_alpha);
    assert_eq!(data.bits_per_sample, 8);
    assert_eq!(data.channels, 4);
    assert_eq!(data.data.len(), 160 * 30);
    assert_eq!(&data.data[0..4], &[0, 0, 0x40, 0xff]);
    let last = data.data.len() - 4;
    assert_eq!(&data.data[last..], &[117, 145, 0x40, 0xff]);
}

#[test]
fn build_image_data_scales_down_large_images() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("big.png");
    write_png(&path, 2000, 1000, |_, _| Rgba([10, 20, 30, 255]));

    let data = build_image_data(&path).unwrap();
    assert_eq!(data.width, 1024);
    assert_eq!(data.height, 512);
    assert_eq!(data.rowstride, 1024 * 4);
    assert_eq!(data.data.len(), (data.rowstride * data.height) as usize);
}

#[test]
fn build_image_data_rejects_missing_and_invalid_files() {
    let dir = TempDir::new().unwrap();
    assert!(build_image_data(&dir.path().join("missing.png")).is_err());

    let broken = dir.path().join("broken.png");
    fs::write(&broken, b"not an image").unwrap();
    assert!(build_image_data(&broken).is_err());
}

#[test]
fn build_hints_handles_present_missing_and_empty_paths() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("shot.png");
    write_png(&path, 8, 8, |_, _| Rgba([0, 0, 0, 255]));

    let hints = build_hints(path.to_str().unwrap());
    assert_eq!(hints.image_path.as_deref(), path.to_str());
    assert!(hints.image_data.is_some());
    let map = hints.to_dbus_map();
    assert!(map.contains_key("image-path"));
    assert!(map.contains_key("image-data"));

    let missing_hints = build_hints(dir.path().join("missing.png").to_str().unwrap());
    assert!(missing_hints.image_path.is_some());
    assert!(missing_hints.image_data.is_none());

    let empty_hints = build_hints("");
    assert!(empty_hints.is_empty());
}

#[test]
fn send_with_transport_constructs_request_and_falls_back_on_hint_error() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("shot.png");
    write_png(&path, 8, 8, |_, _| Rgba([0, 0, 0, 255]));

    let mut transport = MockTransport::new();
    transport.fail_with_hints = true;

    send_with_transport(
        &transport,
        "GlowSnap",
        "Screenshot saved.",
        path.to_str().unwrap(),
    )
    .unwrap();
    let reqs = transport.requests.borrow();
    assert_eq!(reqs.len(), 2);
    assert_eq!(reqs[0].app_name, APP_NAME);
    assert_eq!(reqs[0].app_icon, APP_NAME);
    assert_eq!(reqs[0].replaces_id, 0);
    assert_eq!(reqs[0].expire_timeout, -1);
    assert!(!reqs[0].hints.is_empty());
    assert!(reqs[1].hints.is_empty());
}

#[test]
fn send_with_transport_propagates_dbus_error() {
    let mut transport = MockTransport::new();
    transport.fail_always = true;
    let err = send_with_transport(&transport, "GlowSnap", "Body", "").unwrap_err();
    assert!(matches!(err, NotificationError::Transport(_)));
}
