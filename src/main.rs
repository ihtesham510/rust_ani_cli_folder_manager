use indicatif::{MultiProgress, ProgressBar, ProgressState, ProgressStyle};
use std::ffi::OsString;
use std::fmt::Write;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tracing::{error, info};
use tracing_subscriber::fmt::init;

use regex::Regex;
use tokio::fs::{self, File, create_dir, read_dir, remove_file, try_exists};
use tokio::io;
use tokio::sync::Semaphore;

#[derive(Clone)]
struct FileInfo {
    name: OsString,
    formatted_name: String,
    path: PathBuf,
}

static PATH: &str = "/mnt/c/Users/Ihtesham ul haq/Videos/anime";

type MultiProgressArc = Arc<MultiProgress>;

#[tokio::main]
async fn main() -> io::Result<()> {
    let progress_arc: MultiProgressArc = Arc::new(MultiProgress::new());
    progress_arc.set_draw_target(indicatif::ProgressDrawTarget::stderr_with_hz(10));
    init();
    let mut entries = read_dir(PATH).await?;
    let mut files_to_move: Vec<FileInfo> = Vec::new();

    while let Some(entry) = entries.next_entry().await? {
        let file_type = entry.file_type().await?;
        let file_path = entry.path();
        let file_name = entry.file_name();

        if file_type.is_file() {
            if file_path.extension() == Some("mp4".as_ref()) {
                let formatted_name = format_name(file_name.clone());

                files_to_move.push(FileInfo {
                    name: file_name,
                    formatted_name,
                    path: file_path,
                });
            }
        }
    }

    let semaphore = Arc::new(Semaphore::new(3));

    let handles: Vec<_> = files_to_move
        .into_iter()
        .map(|file| {
            let arc = progress_arc.clone();
            let semaphore = semaphore.clone();
            tokio::spawn(async move {
                let _permit = semaphore.acquire_owned().await.unwrap();
                move_file(file, arc.clone()).await;
            })
        })
        .collect();
    let total_handlers = handles.iter().clone().len();

    for handle in handles {
        handle.await.unwrap();
    }
    if total_handlers == 0 {
        println!("Nothing to move all set");
    } else {
        println!("Moved {} files", total_handlers);
    }
    Ok(())
}

const BUFFER_SIZE: usize = 8192;

async fn move_file(file: FileInfo, arc: MultiProgressArc) {
    let file_path = file.path;
    let path_name = file_path.to_string_lossy().to_string();
    let file_name = file.name.to_string_lossy().to_string();
    let formatted_path = format!("{PATH}/{}", file.formatted_name);
    let formatted_file_path = format!("{formatted_path}/{file_name}");

    if !try_exists(&formatted_path).await.unwrap_or(false) {
        if let Err(err) = create_dir(&formatted_path).await {
            error!("Error creating directory: {err:?}");
        } else {
            info!("📁 folder created: {formatted_path}");
        }
    }

    let metadata = match fs::metadata(&path_name).await {
        Ok(m) => m,
        Err(err) => {
            error!("Error reading file metadata: {err:?}");
            return;
        }
    };

    let total_size = metadata.len();

    let pb = arc.add(ProgressBar::new(total_size));
    pb.set_style(
        ProgressStyle::with_template(
            "[{elapsed_precise}] [{wide_bar:.cyan/blue}] {bytes}/{total_bytes} ({eta})",
        )
        .unwrap()
        .with_key("eta", |state: &ProgressState, w: &mut dyn Write| {
            write!(w, "{:.1}s", state.eta().as_secs_f64()).unwrap()
        })
        .progress_chars("=>-"),
    );

    if let Err(err) = copy_with_progress(&path_name, &formatted_file_path, pb.clone()).await {
        error!("Error copying file: {err:?}");
        return;
    }

    if let Err(err) = remove_file(&file_path).await {
        error!("Error removing file: {err:?}");
        return;
    }

    pb.finish();
}

async fn copy_with_progress(
    src: &str,
    dst: &str,
    progress: ProgressBar,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut src_file = File::open(src).await?;
    let mut dst_file = File::create(dst).await?;
    let mut buffer = vec![0u8; BUFFER_SIZE];

    loop {
        let n = src_file.read(&mut buffer).await?;
        if n == 0 {
            break;
        }
        dst_file.write_all(&buffer[..n]).await?;
        progress.inc(n as u64);
    }

    dst_file.sync_all().await?;
    progress.finish_and_clear();
    Ok(())
}

fn format_name(name: OsString) -> String {
    let name = name.to_string_lossy();
    let re = Regex::new(r"\s*Episode\s+\d+\.mp4$").unwrap();
    re.replace(&name, "").to_string()
}
