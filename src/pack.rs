//! `obscrawl pack` — pack a crawl output directory (Markdown files +
//! index.json) into one zip archive for RAG ingestion or archiving.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

pub struct PackArgs {
    pub dir: PathBuf,
    pub out: PathBuf,
}

fn collect_files(dir: &Path, prefix: &str, out: &mut Vec<(PathBuf, String)>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = format!(
            "{prefix}{}",
            entry.file_name().to_string_lossy().replace('\\', "/")
        );
        if path.is_dir() {
            collect_files(&path, &format!("{name}/"), out);
        } else {
            out.push((path, name));
        }
    }
}

/// Zip the directory. Returns (files, bytes).
pub fn pack(args: &PackArgs) -> Result<(usize, u64)> {
    let mut files = Vec::new();
    collect_files(&args.dir, "", &mut files);
    files.sort_by(|a, b| a.1.cmp(&b.1));

    let file = std::fs::File::create(&args.out)
        .with_context(|| format!("creating {}", args.out.display()))?;
    let mut writer = zip::ZipWriter::new(file);
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let mut count = 0usize;
    let mut total = 0u64;
    for (path, name) in &files {
        let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        writer
            .start_file(name.as_str(), options)
            .with_context(|| format!("zipping {name}"))?;
        std::io::Write::write_all(&mut writer, &bytes)?;
        count += 1;
        total += bytes.len() as u64;
    }
    writer.finish().context("finishing zip")?;
    Ok((count, total))
}

pub fn run(args: &PackArgs) -> Result<()> {
    if !args.dir.is_dir() {
        anyhow::bail!("pack: {} is not a directory", args.dir.display());
    }
    let (count, total) = pack(args)?;
    eprintln!("packed {count} files, {total} bytes into {}", args.out.display());
    Ok(())
}
