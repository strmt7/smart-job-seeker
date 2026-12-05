//! Admit the reviewed ROCm bundle in the compiled test harness only.
use super::*;

const REQUEST: &str = "WAYPOINT_TEST_ROCM_CANDIDATE";
const PIN: &str = include_str!("../../../../tools/windows-rocm-candidate.json");
const DIRECTORIES: &[&str] = &[
    ".kpack",
    "hipblaslt",
    "hipblaslt/library",
    "hipblaslt/library/gfx1201",
    "rocblas",
    "rocblas/library",
];

#[derive(Deserialize)]
struct Recipe {
    schema: u32,
    backend: String,
    target: String,
    build: String,
    commit: String,
    runtime_inventory: Inventory,
}

#[derive(Deserialize)]
struct Inventory {
    files: usize,
    bytes: u64,
    sha256: String,
}

/// Returns the optional requested ROCm qualification bundle after checking the owned qualification
/// context, task guard and local candidate location. Does not run the model.
///
/// # Errors
/// Reports unauthorized qualification context, invalid location, guard or bundle verification
/// failure.
pub(super) fn verify_requested(check: &RequestGuard) -> Result<Option<VerifiedRuntime>, String> {
    let Some(candidate) = std::env::var_os(REQUEST) else {
        return Ok(None);
    };
    if !owned_qualification() {
        return Err("ROCm qualification requires the owned native workflow launcher".into());
    }
    check()?;
    let target = canonical_local_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"))?;
    let candidate = canonical_local_dir(Path::new(&candidate))?;
    if candidate == target || !candidate.starts_with(&target) {
        return Err(
            "Choose a private ROCm qualification bundle under this checkout's target directory"
                .into(),
        );
    }
    verify_bundle(&candidate.join("app/dependencies/llama-cpp/llama-server.exe")).map(Some)
}

/// Returns the verified bundle for the supplied runtime executable using the embedded ROCm
/// qualification recipe and retained file inventory.
///
/// # Errors
/// Reports invalid or unsupported recipe or missing or mismatched bundle artifacts.
pub(super) fn verify_bundle(binary: &Path) -> Result<VerifiedRuntime, String> {
    let recipe: Recipe =
        serde_json::from_str(PIN).map_err(|_| "Invalid ROCm qualification recipe")?;
    if recipe.schema != 1 || recipe.backend != "ROCm" || recipe.target != "gfx1201" {
        return Err("Unrecognized ROCm qualification recipe".into());
    }
    hold_bundle(binary, recipe)
}

fn hold_bundle(binary: &Path, recipe: Recipe) -> Result<VerifiedRuntime, String> {
    let root = canonical_local_dir(binary.parent().ok_or("Missing ROCm runtime directory")?)?;
    let expected = recipe.runtime_inventory;
    let mut folders = vec![String::new()];
    let mut directories = Vec::new();
    let mut files = Vec::new();
    let mut inventory = BTreeMap::new();
    let mut remaining = expected.bytes;
    while let Some(folder) = folders.pop() {
        let directory = if folder.is_empty() {
            root.clone()
        } else {
            root.join(&folder)
        };
        // Hold directories as well as files so directory replacement cannot
        // redirect the loader after verification.
        let held = OpenOptions::new()
            .read(true)
            .share_mode(1)
            .custom_flags(0x0220_0000)
            .open(&directory)
            .map_err(|_| "Cannot hold the ROCm qualification directory")?;
        let info = held.metadata().map_err(|error| error.to_string())?;
        if !info.is_dir() || crate::recorded_preview::linked(&info) {
            return Err("ROCm qualification requires ordinary local directories".into());
        }
        directories.push(held);
        for entry in fs::read_dir(&directory).map_err(|error| error.to_string())? {
            let entry = entry.map_err(|error| error.to_string())?;
            let name = entry
                .file_name()
                .into_string()
                .map_err(|_| "Invalid ROCm runtime name")?;
            let relative = if folder.is_empty() {
                name
            } else {
                format!("{folder}/{name}")
            };
            let kind = entry.file_type().map_err(|error| error.to_string())?;
            if kind.is_dir() && DIRECTORIES.contains(&relative.as_str()) {
                folders.push(relative);
                continue;
            }
            if !kind.is_file() || files.len() == expected.files {
                return Err("Unexpected entry in the ROCm qualification inventory".into());
            }
            let file = hold_file(&entry.path(), remaining, false)?;
            remaining -= file.metadata().map_err(|error| error.to_string())?.len();
            inventory.insert(relative.clone(), held_file_sha256(&file)?);
            files.push((PathBuf::from(relative), file));
        }
    }
    let inventory_sha256 = waypoint_domain::sha256_hex(json!(inventory).to_string().as_bytes());
    if files.len() != expected.files
        || remaining != 0
        || inventory_sha256 != expected.sha256
        || !inventory.contains_key("llama-server.exe")
    {
        return Err("ROCm runtime bytes differ from the reviewed qualification inventory".into());
    }
    Ok(VerifiedRuntime {
        binary: root.join("llama-server.exe"),
        backend: NativeBackend::Rocm {
            target: recipe.target,
        },
        allocator: NativeAllocator::Default,
        version: recipe.build,
        commit: recipe.commit,
        inventory_sha256,
        files,
        _directories: directories,
    })
}

#[test]
fn rejects_the_wrong_rocm_device_target() {
    let backend = NativeBackend::Rocm {
        target: "gfx1201".into(),
    };
    let listing = "ROCm0: Other adapter (32768 MiB, 32000 MiB free)\nROCm1: Radeon (16304 MiB, 15280 MiB free)";
    let identities = "Device 0: Other adapter, gfx1100 (0x1100), VMM: no\nDevice 1: Radeon, gfx1201 (0x1201), VMM: no";
    assert!(largest_device(listing, &backend).is_none());
    assert!(largest_device(
        &format!("{listing}\nDevice 2: Radeon, gfx1201 (0x1201)"),
        &backend
    )
    .is_none());
    assert_eq!(
        largest_device(&format!("{listing}\n{identities}"), &backend)
            .unwrap()
            .id,
        "ROCm1"
    );
    assert!(largest_device(&format!("{listing}\n{identities}"), &NativeBackend::Vulkan).is_none());
}

#[test]
fn checks_the_nested_rocm_bytes_and_preserves_them_when_staging() {
    let folder = tempfile::tempdir().unwrap();
    let binary = folder.path().join("llama-server.exe");
    let kernel_dir = folder.path().join(".kpack");
    fs::create_dir(&kernel_dir).unwrap();
    fs::write(&binary, b"exe").unwrap();
    let kernel = kernel_dir.join("kernel.bin");
    fs::write(&kernel, b"kernel").unwrap();
    let hashes = json!({"llama-server.exe":waypoint_domain::sha256_hex(b"exe"),
        ".kpack/kernel.bin":waypoint_domain::sha256_hex(b"kernel")});
    let recipe = || Recipe {
        schema: 1,
        backend: "ROCm".into(),
        build: "test".into(),
        commit: "test".into(),
        target: "gfx1201".into(),
        runtime_inventory: Inventory {
            files: 2,
            bytes: 9,
            sha256: waypoint_domain::sha256_hex(hashes.to_string().as_bytes()),
        },
    };
    let held = hold_bundle(&binary, recipe()).unwrap();
    let stage = tempfile::tempdir().unwrap();
    held.copy_locked_files(stage.path(), &|| Ok(())).unwrap();
    assert_eq!(
        fs::read(stage.path().join(".kpack/kernel.bin")).unwrap(),
        b"kernel"
    );
    drop(held);
    fs::write(kernel, b"change").unwrap();
    assert!(hold_bundle(&binary, recipe()).is_err());
}

#[test]
#[ignore = "requires a reviewed ROCm candidate and an owned native device probe"]
fn verified_rocm_candidate_enumerates_its_kernel_target() {
    let check: RequestGuard = Arc::new(|| Ok(()));
    let bundle = verify_requested(&check)
        .unwrap()
        .expect("Select a private ROCm candidate");
    let profile = tempfile::tempdir().unwrap();
    let DeviceProbe::Selected(device) =
        device_probe(&bundle, profile.path(), check.as_ref()).unwrap()
    else {
        panic!("Select a ROCm candidate on a shorter local path");
    };
    profile.close().unwrap();
    println!(
        "ROCm device evidence: {}",
        json!({"backend":bundle.backend.name(),
        "target":bundle.backend.target(),"build":bundle.version,"commit":bundle.commit,
        "runtime_inventory_sha256":bundle.inventory_sha256,"device":device.id,
        "device_name":device.name,"total_mib":device.total_mib,"free_mib":device.free_mib,
        "probe_tree_drained":true})
    );
}
