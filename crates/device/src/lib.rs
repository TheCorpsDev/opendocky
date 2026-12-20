//! Collegamento con l'AKP03E rev. 2 tramite mirajazz: immagini, luminosità, keep-alive e
//! lettura degli ingressi. Formato confermato sul dispositivo: JPEG ruotato di 90°.

use std::{sync::Arc, time::Duration};

use image::{DynamicImage, RgbImage};
use mirajazz::{
    device::{list_devices, Device, DeviceQuery},
    error::MirajazzError,
    state::DeviceStateReader,
    types::{DeviceInput, ImageFormat, ImageMirroring, ImageMode, ImageRotation},
};
use opendocky_core::input::{parse_report, Input};

const QUERY: DeviceQuery = DeviceQuery::new(65440, 1, 0x0300, 0x3002);
const PROTOCOL: usize = 3;
/// 6 tasti con display + 3 tondi.
const KEYS: usize = 9;
const KNOBS: usize = 3;

pub struct Akp03 {
    device: Device,
    reader: Arc<DeviceStateReader>,
}

fn noop(_: u8, _: u8) -> Result<DeviceInput, MirajazzError> {
    Ok(DeviceInput::NoData)
}

fn err(e: MirajazzError) -> String {
    e.to_string()
}

impl Akp03 {
    /// Il dispositivo è collegato? Lo cerca senza aprirlo.
    pub async fn present() -> Result<bool, String> {
        Ok(!list_devices(&[QUERY]).await.map_err(err)?.is_empty())
    }

    /// `Ok(None)` se il dispositivo non è collegato.
    pub async fn open() -> Result<Option<Self>, String> {
        let Some(info) = list_devices(&[QUERY]).await.map_err(err)?.into_iter().next() else {
            return Ok(None);
        };
        let device = Device::connect(&info, PROTOCOL, KEYS, KNOBS).await.map_err(err)?;
        let reader = device.get_reader(noop);
        device.clear_all_button_images().await.map_err(err)?;
        Ok(Some(Self { device, reader }))
    }

    pub async fn set_brightness(&self, percent: u8) -> Result<(), String> {
        self.device.set_brightness(percent).await.map_err(err)
    }

    /// Invia le immagini ai tasti `0..images.len()` e le mostra tutte insieme.
    /// Ogni immagine va alla sua dimensione (quadrata).
    pub async fn draw(&self, images: &[RgbImage]) -> Result<(), String> {
        for (index, img) in images.iter().enumerate() {
            self.send(index, img).await?;
        }
        self.device.flush().await.map_err(err)
    }

    /// Come `draw`, ma solo per i tasti dati: chi ridisegna ogni secondo (un timer) non rimanda gli altri.
    pub async fn draw_some(&self, images: &[(usize, RgbImage)]) -> Result<(), String> {
        for (index, img) in images {
            self.send(*index, img).await?;
        }
        self.device.flush().await.map_err(err)
    }

    async fn send(&self, index: usize, img: &RgbImage) -> Result<(), String> {
        let format = ImageFormat {
            mode: ImageMode::JPEG,
            size: (img.width() as usize, img.height() as usize),
            rotation: ImageRotation::Rot90,
            mirror: ImageMirroring::None,
        };
        self.device.set_button_image(index as u8, format, DynamicImage::ImageRgb8(img.clone())).await.map_err(err)
    }

    /// Il firmware, senza questo segnale periodico, torna al suo simbolo.
    pub async fn keep_alive(&self) -> Result<(), String> {
        self.device.keep_alive().await.map_err(err)
    }

    /// Prossimo ingresso, o `None` se entro `timeout` non succede nulla.
    pub async fn read(&self, timeout: Duration) -> Result<Option<Input>, String> {
        let data = self.reader.raw_read_data_with_timeout(512, timeout).await.map_err(err)?;
        Ok(data.and_then(|d| parse_report(&d)))
    }

    pub async fn shutdown(&self) {
        let _ = self.device.shutdown().await;
    }
}
