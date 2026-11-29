use std::{fs, os::unix::fs::PermissionsExt, process::Command};

#[test]
fn installs_zstd_tar_with_extraction_mapping() -> anyhow::Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let archive = root.join("fixture.TAR.ZST");
    let contents = b"#!/bin/sh\nprintf 'zstd fixture\\n'\n";
    let mut header = tar::Header::new_gnu();
    header.set_size(contents.len() as u64);
    header.set_mode(0o755);
    header.set_cksum();
    let encoder = zstd::stream::write::Encoder::new(fs::File::create(&archive)?, 1)?;
    let mut tar = tar::Builder::new(encoder);
    tar.append_data(&mut header, "package/fixture", &contents[..])?;
    tar.into_inner()?.finish()?;

    let manifest = root.join("fixture.json");
    fs::write(
        &manifest,
        serde_json::to_vec(&serde_json::json!({
            "version": "1.0",
            "homepage": "https://example.com",
            "license": "MIT",
            "url": reqwest::Url::from_file_path(&archive).unwrap().as_str(),
            "hash": scoop_linux::download::digest(&archive)?,
            "extract_dir": "package",
            "extract_to": "bin",
            "bin": "bin/fixture",
        }))?,
    )?;
    let package_root = root.join("scoop");
    fs::create_dir(&package_root)?;
    fs::write(package_root.join(".bucket-sources.json"), "{}")?;
    let output = Command::new(env!("CARGO_BIN_EXE_scoop"))
        .env("SCOOP", &package_root)
        .env("XDG_CONFIG_HOME", root.join("config"))
        .args(["install", "--no-update"])
        .arg(&manifest)
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let installed = package_root.join("bin/fixture");
    assert_eq!(fs::read(&installed)?, contents);
    assert_ne!(fs::metadata(&installed)?.permissions().mode() & 0o111, 0);
    Ok(())
}
