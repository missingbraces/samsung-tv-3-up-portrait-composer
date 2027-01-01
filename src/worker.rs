use crate::{
    catalog::{FileStamp, jpeg_files},
    export::{ExportSummary, generate},
    model::Composition,
    photos::{load_oriented, thumbnail},
};
use eframe::egui::{ColorImage, Context};
use image::{ImageDecoder, ImageReader};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{Receiver, SyncSender, sync_channel},
    },
    thread,
};

pub struct PhotoInfo {
    pub stamp: FileStamp,
    pub dimensions: [u32; 2],
    pub created_ns: Option<u128>,
    pub date_taken: Option<u128>,
}

pub enum Event {
    ScanStart(u64, usize),
    Photo(u64, PhotoInfo),
    ScanDone(u64, Vec<String>),
    ScanError(u64, String),
    Image {
        stamp: FileStamp,
        preview: bool,
        result: Result<ColorImage, String>,
    },
    Exported {
        composition: Composition,
        result: Result<ExportSummary, String>,
    },
}

pub struct ImageJob {
    pub stamp: FileStamp,
    pub preview: bool,
}

pub struct Workers {
    pub events: Receiver<Event>,
    pub images: SyncSender<ImageJob>,
    sender: SyncSender<Event>,
    epoch: Arc<AtomicU64>,
}

fn probe(path: &Path) -> anyhow::Result<PhotoInfo> {
    let stamp = FileStamp::read(path)?;
    let mut decoder = ImageReader::open(path)?.into_decoder()?;
    let (mut w, mut h) = decoder.dimensions();
    use image::metadata::Orientation;
    if matches!(
        decoder.orientation()?,
        Orientation::Rotate90
            | Orientation::Rotate270
            | Orientation::Rotate90FlipH
            | Orientation::Rotate270FlipH
    ) {
        std::mem::swap(&mut w, &mut h);
    }
    let date_taken = decoder
        .exif_metadata()
        .ok()
        .flatten()
        .and_then(crate::photos::date_taken);
    let created_ns = std::fs::metadata(path)?
        .created()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos());
    Ok(PhotoInfo {
        created_ns,
        date_taken,
        stamp,
        dimensions: [w, h],
    })
}

fn send(sender: &SyncSender<Event>, ctx: &Context, event: Event) -> bool {
    if sender.send(event).is_err() {
        return false;
    }
    ctx.request_repaint();
    true
}

impl Workers {
    pub fn new(ctx: &Context) -> Self {
        let (sender, events) = sync_channel(12);
        let (images, jobs) = sync_channel::<ImageJob>(32);
        let image_sender = sender.clone();
        let context = ctx.clone();
        thread::spawn(move || {
            while let Ok(job) = jobs.recv() {
                let result = (|| -> anyhow::Result<ColorImage> {
                    job.stamp.verify()?;
                    let image = load_oriented(&job.stamp.path)?;
                    let size = if job.preview {
                        [1000, 1500]
                    } else {
                        [160, 240]
                    };
                    let thumb = thumbnail(&image, size[0], size[1]);
                    job.stamp.verify()?;
                    let (w, h) = thumb.dimensions();
                    Ok(ColorImage::from_rgba_unmultiplied(
                        [w as usize, h as usize],
                        thumb.as_raw(),
                    ))
                })()
                .map_err(|e| format!("{e:#}"));
                if !send(
                    &image_sender,
                    &context,
                    Event::Image {
                        stamp: job.stamp,
                        preview: job.preview,
                        result,
                    },
                ) {
                    break;
                }
            }
        });
        Self {
            events,
            images,
            sender,
            epoch: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn scan(&self, folder: PathBuf, ctx: Context) -> u64 {
        let epoch = self.epoch.fetch_add(1, Ordering::Relaxed) + 1;
        let generation = self.epoch.clone();
        let sender = self.sender.clone();
        thread::spawn(move || {
            let files = match jpeg_files(&folder) {
                Ok(files) => files,
                Err(error) => {
                    send(&sender, &ctx, Event::ScanError(epoch, format!("{error:#}")));
                    return;
                }
            };
            if !send(&sender, &ctx, Event::ScanStart(epoch, files.len())) {
                return;
            }
            let mut errors = vec![];
            for path in files {
                if generation.load(Ordering::Relaxed) != epoch {
                    return;
                }
                match probe(&path) {
                    Ok(photo) => {
                        if !send(&sender, &ctx, Event::Photo(epoch, photo)) {
                            return;
                        }
                    }
                    Err(error) => errors.push(format!("{}: {error:#}", path.display())),
                }
            }
            send(&sender, &ctx, Event::ScanDone(epoch, errors));
        });
        epoch
    }

    pub fn export(&self, composition: Composition, path: PathBuf, ctx: Context) {
        let sender = self.sender.clone();
        thread::spawn(move || {
            let result = generate(&composition, &path).map_err(|e| format!("{e:#}"));
            send(
                &sender,
                &ctx,
                Event::Exported {
                    composition,
                    result,
                },
            );
        });
    }
}
