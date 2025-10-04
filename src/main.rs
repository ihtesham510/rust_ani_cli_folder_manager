use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

use regex::Regex;
use tokio::fs::{copy, create_dir, read_dir, remove_file, try_exists};
use tokio::io;
use tokio::sync::Mutex;

struct File {
    name: OsString,
    formatted_name: String,
    path: PathBuf,
}

type FilesToMove = Arc<Mutex<Vec<File>>>;

#[tokio::main]
async fn main() -> io::Result<()> {
    let path = "/mnt/c/Users/Ihtesham ul haq/Videos/anime";

    let mut entries = read_dir(path).await?;
    let files_to_move: FilesToMove = Arc::new(Mutex::new(Vec::new()));

    while let Some(entry) = entries.next_entry().await? {
        let file_type = entry.file_type().await?;
        let file_path = entry.path();
        let file_name = entry.file_name();
        let formatted_name = format_name(file_name.clone());
        if file_type.is_file() {
            if let Some(ext) = file_path.extension() {
                if ext == "mp4" {
                    files_to_move.lock().await.push(File {
                        name: file_name.clone(),
                        formatted_name: formatted_name.clone(),
                        path: file_path.clone(),
                    });
                }
            }
        }
    }
    let handle = tokio::spawn(async move {
        let _files_to_move = files_to_move.clone();
        for file in _files_to_move.lock().await.iter() {
            let file_path = file.path.clone();
            let path_name = file_path.clone().into_os_string().into_string().unwrap();
            let name = file.name.clone();
            let _name = name.into_string().unwrap();
            let formatted_name = file.formatted_name.clone();
            let formatted_path = format!("{path}/{formatted_name}");
            let formatted_file_path = format!("{formatted_path}/{_name}");

            if !try_exists(formatted_path.clone()).await.unwrap_or(false) {
                if let Err(_err) = create_dir(formatted_path.clone()).await {
                    eprintln!("Error while creating directory {_err:?}");
                } else {
                    println!("folder created : {formatted_path}");
                }
            }
            if let Err(_err) = copy(path_name.clone(), formatted_file_path).await {
                eprintln!("error while moving file {_err:?}");
            }
            if let Ok(true) = try_exists(file_path.clone()).await {
                if let Err(_err) = remove_file(file_path.clone()).await {
                    eprintln!("Error while removing file : {_err:?}");
                } else {
                    println!("✅ file moved : {formatted_name}");
                }
            } else {
                println!("⚠️ File not found: {_name}");
            }
        }
    });
    handle.await.unwrap();

    Ok(())
}

fn format_name(name: OsString) -> String {
    let _name = name.into_string().unwrap();
    let re = Regex::new(r"\s*Episode\s+\d+\.mp4$").unwrap();
    let formatted_name: String = re.replace(&_name, "").to_string();
    formatted_name
}
